import assert from "node:assert/strict"
import { readFile } from "node:fs/promises"
import { join } from "node:path"
import { test } from "node:test"
import { decodePictures, insertPictures, pack } from "./pack.ts"

const fixture = join(import.meta.dirname, "fixture")
const placement = {
  entry: "card.ts",
  height: 612,
  heading: "A folded card",
  after: "The bronze pin stays where it is.",
}
const source = await readFile(join(fixture, "post.mdx"), "utf8")

test("inserts only standalone blocks at distinct H2 paragraph ends and decodes exact strings", () => {
  const other = { entry: "other.ts", height: 280, heading: "Other card", after: "An owl lands here." }
  const original = "\uFEFF" + (source + `

\`\`\`mdx
## Other card

An owl lands here.
<Html height={999} html={"as an example"} />
\`\`\`

## Other card

An owl lands here.${"  "}

> An owl lands here.

## Later

An owl lands here.`).replaceAll("\n", "\r\n")
  // Deliberately place the scenes out of order in the plan.
  const first = '<title>"A", café 🪭 &amp; &#10; {x}</title>\n<p>\\ \u2028 \r\n new line</p>'
  const second = '<div data-test="<&>">"B"</div>'
  const { upload, pictures, headings } = insertPictures(original, [other, placement], [second, first])
  assert.deepEqual(pictures, [{ height: placement.height, html: first }, { height: other.height, html: second }])
  assert.deepEqual(headings, [placement.heading, other.heading])
  let restored = upload
  for (const [scene, html] of [[placement, first], [other, second]] as const) {
    const literal = `<Html height={${scene.height}} html={${JSON.stringify(html)}} />`
    assert.ok(restored.includes(`\r\n\r\n${literal}\r\n\r\n`))
    restored = restored.replace(`\r\n\r\n${literal}\r\n`, "")
  }
  assert.deepEqual(Buffer.from(restored), Buffer.from(original))
})

test("rejects missing, ambiguous and non-paragraph anchors", () => {
  const insert = (value: string) => insertPictures(value, [placement], ["<p>picture</p>"])
  assert.throws(() => insert(source.replace(`## ${placement.heading}`, "## Moved title")), /one H2/)
  assert.throws(() => insert(source + `\n\n## ${placement.heading}`), /found 2/)
  assert.throws(() => insert(source.replace(placement.after, "Revised.")), /one paragraph/)
  assert.throws(() => insert(source.replace(placement.after, `${placement.after} One more sentence.`)), /one paragraph/)
  assert.throws(() => insert(source + `\n\n${placement.after}`), /found 2/)
  assert.throws(() => insertPictures(source, [placement, placement], ["a", "b"]), /different insertion point/)
})

test("rejects a previously packed or marked draft", () => {
  const insert = (value: string) => insertPictures(value, [placement], ["<p>picture</p>"])
  assert.throws(() => insert(insert(source).upload), /contains <Html>/)
  assert.throws(() => insert(source.replace("state: draft", "state: draft, nodes: {}")), /tracking metadata/)
  assert.throws(() => insert(source.replace('publication: null', 'publication: null\n"@leaflet": {binding: {}}')),
    /binding/)
  assert.throws(() => insert(source + '\n\n<Block entity="remote" />'), /contains <Block>/)
  assert.throws(() => insert(source + '\n\n<Page draft="second">\n\nA different page.\n\n</Page>'),
    /contains <Page>/)
})

test("packs byte-identically twice and preserves the source file", async () => {
  const plan = join(fixture, "post.json")
  const first = await pack(plan)
  const original = await Promise.all([readFile(first.uploadPath), readFile(first.previewPath)])
  const second = await pack(plan)
  assert.equal(second.summary, first.summary)
  assert.deepEqual(await Promise.all([readFile(second.uploadPath), readFile(second.previewPath)]), original)
  assert.equal(await readFile(join(fixture, "post.mdx"), "utf8"), source)
  const [picture] = decodePictures(original[0].toString())
  assert.equal(picture.html, first.pictures[0].html)
  assert.equal(picture.html.match(/<\/script>/gi)?.length, 1)
  assert.ok(picture.html.includes("<\\/ScRiPt>"), "script-end text in art survived bundling safely")
})
