import { spawn } from "node:child_process"
import { createHash } from "node:crypto"
import { mkdir, mkdtemp, readFile, realpath, rename, rm, writeFile } from "node:fs/promises"
import { basename, dirname, join, resolve } from "node:path"
import { pathToFileURL } from "node:url"
import { build } from "esbuild"
import remarkFrontmatter from "remark-frontmatter"
import remarkMdx from "remark-mdx"
import remarkParse from "remark-parse"
import { unified } from "unified"
import { parse as parseYaml } from "yaml"

const mdx = unified().use(remarkParse).use(remarkFrontmatter).use(remarkMdx)
type Node = ReturnType<typeof mdx.parse>["children"][number]
type Placement = { entry: string; height: number; heading: string; after: string }
type Picture = { height: number; html: string }
const kit = import.meta.dirname
export const scratch = resolve(kit, "../../.test-agent/kit")
export const sandbox = "allow-scripts allow-popups allow-forms"

function mapping(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === "object" && !Array.isArray(value)
}

function text(value: unknown): value is string {
  return typeof value === "string" && value.trim().length > 0
}

function readPlan(value: unknown) {
  if (!mapping(value) || !text(value.source) || !Array.isArray(value.scenes) || !value.scenes.length) {
    throw new Error("Plan needs a source path and at least one scene")
  }
  const scenes = value.scenes.map((row: unknown, index): Placement => {
    if (!mapping(row) || !text(row.entry) || !text(row.heading) || !text(row.after)
      || typeof row.height !== "number" || !Number.isInteger(row.height)
      || row.height < 16 || row.height > 1600) {
      throw new Error(`Scene ${index + 1} needs entry, heading, after and an integer height (16–1600)`)
    }
    return { entry: row.entry, heading: row.heading, after: row.after, height: row.height }
  })
  if (new Set(scenes.map(scene => scene.entry)).size !== scenes.length) {
    throw new Error("Use a different entry for each picture")
  }
  return { source: value.source, scenes }
}

function originalNodes(source: string) {
  const { children } = mdx.parse(source)
  const header = children[0]
  const metadata: unknown = header?.type === "yaml" ? parseYaml(header.value) : undefined
  const draft = mapping(metadata) && metadata["@leafbud"]
  if (!mapping(metadata) || metadata.format !== "leafbud-mdx/5" || !mapping(draft)
    || draft.state !== "draft" || !text(draft.id)) {
    throw new Error("Source must be an original leafbud-mdx/5 draft with its local ID")
  }
  if (Object.keys(draft).some(key => key !== "id" && key !== "state")
    || ["@leaflet", "@springleaf", "@delivery", "native"].some(key => Object.hasOwn(metadata, key))) {
    throw new Error("Source has binding or tracking metadata; use the original draft")
  }
  const visit = (node: { type: string; name?: string | null; children?: readonly typeof node[] }) => {
    if ((node.type === "mdxJsxFlowElement" || node.type === "mdxJsxTextElement")
      && ["Html", "Block", "Page"].includes(node.name ?? "")) {
      throw new Error(`Source already contains <${node.name}>; use the original linear draft`)
    }
    node.children?.forEach(visit)
  }
  children.forEach(visit)
  return children
}

function locate(source: string, nodes: Node[], { heading, after }: Placement) {
  // Require the literal H2 and paragraph ending in the native source. AST positions
  // keep heading-like code, nested paragraphs and later sections out of the search.
  const headings = nodes.map((node, index) => {
    if (node.type !== "heading" || node.depth !== 2) return -1
    const [label, ...rest] = node.children
    return !rest.length && label?.type === "text" && label.value === heading ? index : -1
  }).filter(index => index !== -1)
  if (headings.length !== 1) throw new Error(`Expected one H2 "${heading}", found ${headings.length}`)
  const sectionStart = headings[0] + 1
  const sectionEnd = nodes.findIndex((node, index) => index >= sectionStart
    && node.type === "heading" && node.depth <= 2)
  const matches = nodes.slice(sectionStart, sectionEnd === -1 ? undefined : sectionEnd)
    .filter(node => {
      if (node.type !== "paragraph") return false
      const paragraph = source.slice(node.position!.start.offset, node.position!.end.offset).trimEnd()
      if (!paragraph.endsWith(after)) return false
      // Avoid matching only the end of a word.
      return !paragraph.slice(0, -after.length) || /\s$/.test(paragraph.slice(0, -after.length))
    })
  if (matches.length !== 1) {
    throw new Error(`Expected one paragraph ending "${after}" under "${heading}", found ${matches.length}`)
  }
  const end = matches[0].position!.end.offset!
  return end + (source.slice(end).match(/^[ \t]*/)?.[0].length ?? 0)
}

const closingScript = /<\/script(?=[\s/>]|$)/i
const sha256 = (value: string, encoding: "hex" | "base64") => createHash("sha256").update(value).digest(encoding)
const escapeHtml = (value: string) => value.replaceAll("&", "&amp;").replaceAll("<", "&lt;")
  .replaceAll(">", "&gt;").replaceAll('"', "&quot;")

async function bundle(entry: string, heading: string) {
  const output = await build({
    entryPoints: [entry],
    absWorkingDir: kit,
    outfile: "picture.js",
    platform: "browser",
    format: "iife",
    target: "es2022",
    bundle: true,
    minify: true,
    legalComments: "inline",
    metafile: true,
    write: false,
    logLevel: "silent",
  })
  const outputs = Object.values(output.metafile.outputs)
  if (outputs.length !== 1 || outputs[0].imports.length || output.warnings.length) {
    throw new Error(`${entry}: expected one inline script with no external chunks, assets or build warnings`)
  }
  const polyfills = new Set(Object.keys(outputs[0].inputs).flatMap(file => {
    const match = /^(.*\/signal-polyfill)\//.exec(file)
    return match ? [match[1]] : []
  }))
  if (polyfills.size !== 1) throw new Error(`${entry}: expected one copy of signal-polyfill`)
  const script = output.outputFiles[0].text
  if (closingScript.test(script)) throw new Error(`${entry}: bundle contains a closing script tag`)
  // Only the exact bundled script can execute. The scene may use inline styles
  // and embedded data images; network loads fail even if art asks for one.
  const policy = `default-src 'none'; script-src 'sha256-${sha256(script, "base64")}'; style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'`
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="${policy}">
<title>${escapeHtml(heading)}</title>
<style>body{margin:0}</style>
</head>
<body><script>${script}</script></body>
</html>`
}

export function decodePictures(upload: string): Picture[] {
  if (upload.startsWith("\uFEFF")) upload = upload.slice(1)
  return mdx.parse(upload).children.flatMap(node => {
    if (node.type !== "mdxJsxFlowElement" || node.name !== "Html") return []
    const raw = upload.slice(node.position!.start.offset, node.position!.end.offset)
    const prefix = /^<Html height=\{(\d+)\} html=\{"/u.exec(raw)
    if (!prefix || !raw.endsWith("} />")) {
      throw new Error("Upload must contain the generated standalone Html blocks")
    }
    return [{ height: Number(prefix[1]), html: JSON.parse(raw.slice(prefix[0].length - 1, -4)) as string }]
  })
}

export function insertPictures(source: string, scenes: readonly Placement[], frames: readonly string[]) {
  // Micromark's source positions omit the UTF-8 BOM.
  const bom = source.startsWith("\uFEFF") ? "\uFEFF" : ""
  source = source.slice(bom.length)
  const nodes = originalNodes(source)
  const changes = scenes.map((scene, index) => {
    const offset = locate(source, nodes, scene)
    const rest = source.slice(offset)
    const eol = rest.startsWith("\r\n") || (!rest && source.includes("\r\n")) ? "\r\n" : "\n"
    return {
      index, offset,
      insertion: `${eol}${eol}<Html height={${scene.height}} html={${JSON.stringify(frames[index])}} />${eol}`,
    }
  }).sort((left, right) => left.offset - right.offset)
  if (new Set(changes.map(change => change.offset)).size !== changes.length) {
    throw new Error("Use a different insertion point for each picture")
  }
  let upload = source
  for (const change of changes.toReversed()) {
    upload = upload.slice(0, change.offset) + change.insertion + upload.slice(change.offset)
  }
  upload = bom + upload
  const pictures = decodePictures(upload)
  if (pictures.length !== changes.length || pictures.some(({ html, height }, index) => {
    const original = changes[index].index
    return html !== frames[original] || height !== scenes[original].height
  })) {
    throw new Error("Html blocks did not round-trip exactly")
  }
  return { upload, pictures, headings: changes.map(change => scenes[change.index].heading) }
}

function previewDocument(pictures: Picture[], headings: string[]) {
  const frames = pictures.map(({ height, html }, index) => `
  <h2>${escapeHtml(headings[index])}</h2>
  <iframe title="${escapeHtml(headings[index])}" sandbox="${sandbox}" height="${height}"
    srcdoc="${escapeHtml(html).replaceAll("\r", "&#13;").replaceAll("\n", "&#10;")}"></iframe>
`).join("")
  return `<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Post scene preview</title>
<style>
  body { margin: 0; font: 1rem system-ui, sans-serif; }
  h1, h2 { margin: 0; padding: .75rem; font-size: 1rem; overflow-wrap: anywhere; }
  iframe { display: block; width: 100%; border: 0; }
</style>
<main><h1>Post scene preview</h1>${frames}</main>
</html>
`
}

export async function pack(planPath: string) {
  const planFile = await realpath(planPath)
  const base = dirname(planFile)
  const plan = readPlan(JSON.parse(await readFile(planFile, "utf8")))
  const sourceFile = resolve(base, plan.source)
  const source = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(await readFile(sourceFile))
  const entries = await Promise.all(plan.scenes.map(scene => realpath(resolve(base, scene.entry))))
  if (new Set(entries).size !== entries.length) throw new Error("Use a different entry for each picture")
  const frames = await Promise.all(plan.scenes.map((scene, index) => bundle(entries[index], scene.heading)))
  const { upload, pictures, headings } = insertPictures(source, plan.scenes, frames)
  const directory = join(scratch, basename(base))
  await mkdir(directory, { recursive: true })
  const previewPath = join(directory, "preview.html")
  const uploadPath = join(directory, "upload.mdx")
  const preview = previewDocument(pictures, headings)
  const summary = [
    ...pictures.map((picture, index) => `${headings[index]}: ${Buffer.byteLength(picture.html)} bytes, ${picture.height}px`),
    `upload.mdx: ${Buffer.byteLength(upload)} bytes, sha256:${sha256(upload, "hex")}`,
    `preview.html: ${Buffer.byteLength(preview)} bytes, sha256:${sha256(preview, "hex")}`,
  ].join("\n")
  const files = [
    ["upload.mdx", upload],
    ["preview.html", preview],
    ["README.md", `# Local scene build\n\nGenerated by \`blog/kit/pack.ts\` from the plan. Rebuild rather than editing these files.\n\n\`\`\`text\n${summary}\n\`\`\`\n`],
  ]
  const staging = await mkdtemp(join(directory, ".build-"))
  try {
    // Stage every output before replacing any existing build.
    for (const [name, contents] of files) await writeFile(join(staging, name), contents)
    for (const [name] of files) await rename(join(staging, name), join(directory, name))
  } finally {
    await rm(staging, { recursive: true })
  }
  return { planFile, previewPath, uploadPath, pictures, headings, summary }
}

if (process.argv[1] && pathToFileURL(await realpath(process.argv[1])).href === import.meta.url) {
  const args = process.argv.slice(2)
  const open = args[0] === "--open"
  const [plan, ...extra] = open ? args.slice(1) : args
  if (!plan || extra.length) throw new Error("Usage: node pack.ts [--open] <post.json>")
  const result = await pack(plan)
  console.log(`${result.summary}\n${result.uploadPath}\n${result.previewPath}`)
  if (open) {
    const opener = spawn("xdg-open", [result.previewPath], { detached: true, stdio: "ignore" })
    opener.on("error", error => console.error(`Could not open preview: ${error.message}`))
    opener.unref()
  }
}
