import assert from "node:assert/strict"
import type { FrameLocator, Locator } from "playwright"
import type { Journey } from "../frames.ts"

// Use document coordinates: a tall frame may have scrolled at 200% text.
async function pin(prop: Locator) {
  const original = await prop.elementHandle()
  const bounds = () => prop.evaluate(node => {
    const { x, y, width, height } = node.getBoundingClientRect()
    return [x + scrollX, y + scrollY, width, height]
  })
  const rect = await bounds()
  return async () => {
    assert.ok(await prop.evaluate((node, first) => node === first, original))
    assert.deepEqual(await bounds(), rect, `Moved ${prop}`)
  }
}

const centerY = (action: Locator) => action.evaluate(node => {
  const { y, height } = node.getBoundingClientRect()
  return y + scrollY + height / 2
})

const journey: Journey = async ({ page, frames, touch, motion, width, textScale, checkStill }) => {
  assert.equal(frames.length, 2)
  const [slips, lamps] = frames
  const heights = new Map<FrameLocator, number>()
  const button = (frame: FrameLocator, name: string) => frame.getByRole("button", { name, exact: true })
  const act = async (frame: FrameLocator, name: string) => {
    const target = button(frame, name)
    if (touch) await target.tap()
    else await target.press("Enter")
  }
  async function still(frame: FrameLocator, beat: string, caption: string) {
    const stage = frame.locator(`.stage[data-beat="${beat}"]`)
    await stage.waitFor()
    assert.ok((await frame.getByRole("status").innerText()).includes(caption), caption)
    const count = await stage.evaluate(async node => {
      const running = node.getAnimations({ subtree: true })
      await Promise.allSettled(running.map(animation => animation.finished))
      return running.length
    })
    if (motion === "reduce") assert.equal(count, 0)
    heights.set(frame, Math.max(heights.get(frame) ?? 0, await checkStill(frame)))
  }
  const opacity = (frame: FrameLocator, selector: string) =>
    frame.locator(selector).evaluateAll(nodes => nodes.map(node => Number(getComputedStyle(node).opacity)))
  const papers = async (reply: number, news: number) =>
    assert.deepEqual(await opacity(slips, ".stub, .news, .ink"), [reply, news, news])

  await still(slips, "ready", "listening")
  await papers(0, 0)
  await act(slips, "Begin check")
  await still(slips, "waiting", "wait for a reply")
  assert.deepEqual(await opacity(slips, ".request"), [1])
  await act(slips, "Take reply")
  await still(slips, "open", "No touch yet")
  await papers(1, 0)
  const checkStub = await pin(slips.locator(".stub"))
  for (let i = 0; i < 2; i++) {
    const turn = slips.getByRole("status").locator("span")
    const old = await turn.elementHandle()
    await act(slips, "Keep hovering")
    await still(slips, "open", "No result")
    assert.ok(await turn.evaluate((node, last) => node !== last, old))
    await checkStub()
    await papers(1, 0)
  }
  await act(slips, "Touch the key")
  await still(slips, "touched", "Confirmed")
  await checkStub()
  await papers(1, 1)
  if (!touch) assert.ok(await button(slips, "Wind back the touch").evaluate(node => node.matches(":focus")))
  await act(slips, "Wind back the touch")
  await still(slips, "open", "without the press")
  await checkStub()
  await papers(1, 0)
  if (motion === "no-preference") {
    // Reverse a real transition mid-flight, before the note can finish unfolding.
    await act(slips, "Touch the key")
    const note = slips.locator(".news")
    await note.evaluate(async node => {
      const travel = node.getAnimations().find(a => (a as CSSTransition).transitionProperty === "transform")
      if (!travel) throw new Error("No note in flight")
      await travel.ready
      travel.currentTime = Number(travel.effect!.getTiming().delay) + 100
      node.closest("main")!.querySelector<HTMLButtonElement>(".actions button")!.click()
    })
    await still(slips, "open", "without the press")
    await checkStub()
    await papers(1, 0)
  }
  await act(slips, "Previous")
  await still(slips, "waiting", "pencil")
  await act(slips, "Take reply")
  await act(slips, "Touch the key")
  await act(slips, "Replay")
  await still(slips, "ready", "listening")
  await papers(0, 0)

  const checkSheet = await pin(lamps.locator(".sheet"))
  const radio = (name: string) => lamps.getByRole("radio", { name, exact: true })
  const options = ["SUN only", "SUN and MOON"] as const
  const checkPrediction = async (guess: typeof options[number] | undefined, locked: boolean) => {
    const state = locked ? "locked" : "optional"
    const group = lamps.getByRole("group", { name: `What will the reader see on loan? (${state})`, exact: true })
    assert.ok(await group.isVisible())
    const labels = group.locator("label")
    assert.deepEqual((await labels.allInnerTexts()).map(label => label.trim()), [...options])
    for (const name of options) {
      assert.ok(await radio(name).isVisible())
      assert.equal(await radio(name).isDisabled(), locked)
      assert.equal(await radio(name).isChecked(), name === guess)
    }
    if (locked) {
      assert.ok(await labels.evaluateAll(nodes => nodes.every(node => getComputedStyle(node).pointerEvents === "none")))
    }
  }
  const lights = async (sender: number) => {
    await checkSheet()
    assert.deepEqual(await opacity(lamps, ".sender .light, .reader .light"), [sender, sender, 1 - sender, 1 - sender])
  }
  let largestShift = 0
  for (const guess of [undefined, ...options]) {
    await still(lamps, "predict", "MOON is at the foot")
    await lights(1)
    await checkPrediction(undefined, false)
    if (guess) {
      if (touch) await radio(guess).tap()
      else await radio("SUN only").press(guess === "SUN only" ? "Space" : "ArrowRight")
      assert.ok(await radio(guess).isChecked())
      await checkSheet()
    }
    const showY = await centerY(button(lamps, "Show loan"))
    await act(lamps, "Show loan")
    await still(lamps, "loan", "whole page: SUN and MOON, read only")
    await checkPrediction(guess, true)
    if (!touch) assert.ok(await button(lamps, "Return page").evaluate(node => node.matches(":focus")))
    if (textScale === 1) {
      const shift = Math.abs(await centerY(button(lamps, "Return page")) - showY)
      assert.ok(shift <= 8, `${width}px, ${guess ?? "no guess"}: Show loan → Return page moved ${shift}px`)
      largestShift = Math.max(largestShift, shift)
    }
    await lights(0)
    await act(lamps, "Return page")
    await still(lamps, "returned", "same page again")
    assert.equal(await lamps.locator("fieldset, .actions").count(), 0)
    if (!touch) assert.ok(await button(lamps, "Previous").evaluate(node => node.matches(":focus")))
    await lights(1)
    await act(lamps, "Previous")
    await still(lamps, "loan", "loses access")
    await checkPrediction(guess, true)
    await lights(0)
    await act(lamps, "Previous")
    await still(lamps, "predict", "Only the sender")
    await checkPrediction(guess, false)
    await lights(1)
    await act(lamps, "Replay")
    await checkPrediction(undefined, false)
  }
  if (!touch) {
    await button(slips, "Replay").focus()
    await page.keyboard.press("Tab")
    assert.ok(await radio("SUN only").evaluate(node => node.matches(":focus")), "Tab enters next frame")
  }
  const shift = textScale === 1 ? `; loan-action movement ≤ ${largestShift}px` : ""
  console.log(`${width}px ${motion} ${textScale}×: Slips ≤ ${heights.get(slips)}px; Lamps ≤ ${heights.get(lamps)}px${shift}`)
}

export default journey
