import assert from "node:assert/strict"
import { homedir } from "node:os"
import { access, mkdir, realpath } from "node:fs/promises"
import { dirname, join } from "node:path"
import { pathToFileURL } from "node:url"
import { chromium } from "playwright"
import type { FrameLocator, Page } from "playwright"
import { pack, sandbox } from "./pack.ts"

export type FrameCase = Readonly<{
  width: number
  motion: "reduce" | "no-preference"
  textScale: 1 | 2
  touch: boolean
}>

const normalWidths = [320, 390, 720]
const normalCase = (width: number): FrameCase => ({ width, motion: "reduce", textScale: 1, touch: false })
const cases: readonly FrameCase[] = [
  ...normalWidths.map(normalCase),
  { width: 320, motion: "no-preference", textScale: 1, touch: true },
  { width: 320, motion: "reduce", textScale: 2, touch: false },
]

function additionalWidths(input: string | undefined): number[] {
  if (!input?.trim()) return []
  const widths = new Set(input.split(",").map(part => {
    const value = part.trim()
    const width = Number(value)
    // Chromium's device metrics override allows up to 10,000,000 CSS px.
    if (!/^[0-9]+$/.test(value) || width < 1 || width > 10_000_000) {
      throw new Error(`Invalid FRAME_WIDTHS entry ${JSON.stringify(value)}; expected whole CSS pixels from 1 to 10000000, comma-separated`)
    }
    return width
  }))
  return [...widths].filter(width => !normalWidths.includes(width))
}

export type Journey = (input: FrameCase & {
  page: Page
  frames: FrameLocator[]
  checkStill: (frame: FrameLocator) => Promise<number>
}) => Promise<void>

/** Measure a still and check that all controls can fit and be reached. */
async function checkStill(frame: FrameLocator, test: FrameCase) {
  const state = await frame.locator("post-scene").evaluate(host => {
    const root = host.shadowRoot!
    const document = host.ownerDocument
    return {
      beat: root.querySelector(".stage")!.getAttribute("data-beat"),
      viewport: document.defaultView!.innerWidth,
      width: document.documentElement.clientWidth,
      height: document.documentElement.clientHeight,
      scrollWidth: document.documentElement.scrollWidth,
      scrollHeight: document.documentElement.scrollHeight,
      contentHeight: Math.ceil(document.body.getBoundingClientRect().height),
      controls: Array.from(root.querySelectorAll("button, label"), element => {
        const { width, height, left, right } = element.getBoundingClientRect()
        return { label: element.textContent?.trim(), width, height, left, right }
      }),
    }
  })
  const description = `${test.width}px / ${state.beat} / ${test.textScale}x`
  assert.equal(state.viewport, test.width, `${description}: viewport`)
  assert.ok(state.scrollWidth <= state.width, `${description}: horizontal overflow ${state.scrollWidth}px`)
  if (test.textScale === 1) {
    assert.ok(state.scrollHeight <= state.height, `${description}: ${state.scrollHeight}px needs more than ${state.height}px`)
  }
  for (const control of state.controls) {
    assert.ok(control.width >= 44 && control.height >= 44, `${description}: small "${control.label}" target`)
    assert.ok(control.left >= 0 && control.right <= state.width, `${description}: clipped "${control.label}"`)
  }
  return state.contentHeight
}

async function getJourney(path: string): Promise<Journey | undefined> {
  try {
    await access(path)
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return
    throw error
  }
  const journey: unknown = (await import(pathToFileURL(path).href)).default
  assert.equal(typeof journey, "function", `${path} must default export a Journey`)
  return journey as Journey
}

async function run(plan: string, journeyPath?: string) {
  const extraWidths = additionalWidths(process.env.FRAME_WIDTHS)
  const output = await pack(plan)
  const journey = await getJourney(journeyPath ?? join(dirname(output.planFile), "journey.ts"))
  if (!journey && journeyPath) throw new Error(`Journey not found: ${journeyPath}`)
  if (!process.env.TMPDIR || /^\/(?:var\/)?tmp(?:\/|$)/.test(process.env.TMPDIR)) {
    process.env.TMPDIR = join(homedir(), ".cache/opencode/tmp")
  }
  await mkdir(process.env.TMPDIR, { recursive: true })
  const url = pathToFileURL(output.previewPath).href
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium" })
  try {
    for (const test of [...cases, ...extraWidths.map(normalCase)]) {
      const context = await browser.newContext({
        viewport: { width: test.width, height: 850 },
        hasTouch: test.touch,
        reducedMotion: test.motion,
        serviceWorkers: "block",
      })
      const errors: string[] = []
      const page = await context.newPage()
      try {
        page.setDefaultTimeout(4000)
        context.on("page", popup => { errors.push(`Unexpected popup: ${popup.url()}`) })
        page.on("pageerror", error => { errors.push(error.message) })
        page.on("console", message => {
          if (message.type() === "error") errors.push(message.text())
        })
        await context.route("**/*", route => {
          if (route.request().url() === url) return route.continue()
          errors.push(`Unexpected request: ${route.request().url()}`)
          return route.abort()
        })
        await page.goto(url)
        const frames = []
        const iframes = page.locator("iframe")
        assert.equal(await iframes.count(), output.pictures.length)
        for (const [index, picture] of output.pictures.entries()) {
          const iframe = iframes.nth(index)
          assert.equal(await iframe.getAttribute("sandbox"), sandbox)
          assert.equal(await iframe.getAttribute("title"), output.headings[index])
          assert.equal(await iframe.getAttribute("height"), String(picture.height))
          assert.equal(await iframe.getAttribute("srcdoc"), picture.html)
          const frame = iframe.contentFrame()
          await frame.getByRole("main").waitFor()
          assert.equal(await frame.locator("post-scene").count(), 1)
          assert.equal(await frame.getByRole("status").count(), 1)
          assert.equal(await iframe.evaluate(node => (node as HTMLIFrameElement).contentDocument), null,
            "preview must use an opaque origin")
          if (test.textScale === 2) {
            await frame.locator("html").evaluate(html => { html.style.fontSize = "200%" })
          }
          await checkStill(frame, test)
          frames.push(frame)
        }
        if (journey) await journey({ ...test, page, frames, checkStill: frame => checkStill(frame, test) })
        for (const frame of page.frames().slice(1)) {
          assert.equal(frame.url(), "about:srcdoc", "picture navigated out of srcdoc")
        }
      } catch (error) {
        throw new Error(`${test.width}px / ${test.motion} / ${test.textScale}x${errors.length ? `: ${errors.join("\n")}` : ""}`,
          { cause: error })
      } finally {
        await context.close()
      }
      assert.deepEqual(errors, [], "preview tried a request or reported a script error")
    }
    const normal = [...normalWidths, ...extraWidths].join("/")
    console.log(`${output.summary}\nFrames: ${normal}px at normal text and reduced motion, touch and motion at 320px, 200% root text at 320px${journey ? "; journey passed" : "; first stills passed (no journey.ts)"}`)
  } finally {
    await browser.close()
  }
}

if (process.argv[1] && pathToFileURL(await realpath(process.argv[1])).href === import.meta.url) {
  const [plan = join(import.meta.dirname, "fixture/post.json"), journey, ...extra] = process.argv.slice(2)
  if (extra.length) throw new Error("Usage: pnpm test:frames [post.json [journey.ts]]")
  await run(plan, journey)
}
