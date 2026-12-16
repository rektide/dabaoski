// Optional author-side check, never loaded by the page. Run in this checkout.
import { execFile } from "node:child_process"
import { homedir } from "node:os"
import { promisify } from "node:util"
import { steps } from "./flow.ts"
import { wires, loans } from "./model.ts"
import { receipt, scopeRefs, trees, wiringRefs } from "./source.ts"
import { connections } from "./wiring.ts"
import { readdir } from "node:fs/promises"
import assert from "node:assert/strict"

const git = promisify(execFile)
const home = homedir()
const firmware = `${home}/src/${(await readdir(`${home}/src`)).includes("dabaoski") ? "dabaoski" : "le-baoski"}`
const roots = {
  L: firmware, W: firmware, N: firmware, D: firmware,
  G: `${home}/.cargo/git/checkouts/opensk-f9923cb9fd10f688/7d88949`,
  X: `${home}/.cargo/git/checkouts/xous-core-fe73b1af4be67acf/ce9a96e`,
  O: `${home}/.cargo/git/checkouts/opensk-0a2c4f85a2175b2a/46a7593`,
}
const blobs = new Map<string, Promise<string[]>>()
const refs = new Set([...connections, ...wires, ...steps, ...loans, {refs: scopeRefs}, {refs: wiringRefs}].flatMap(row => row.refs.split(" ")))
for (const ref of refs) {
  const { tree, revision, path, start, end } = receipt(ref)
  const object = `${revision}:${path}`
  if (!blobs.has(object)) {
    blobs.set(object, git("git", ["-C", roots[tree], "show", object]).then(({stdout}) => stdout.trimEnd().split("\n")))
  }
  const lines = await blobs.get(object)!
  // Public N citations must describe the exact lines also present in D.
  if (tree === "N" && !["fixedstore","fixedvault","oldlock"].includes(ref.split(":")[0])) {
    const current = `${trees.D[1]}:${path}`
    if (!blobs.has(current)) {
      blobs.set(current, git("git", ["-C", firmware, "show", current]).then(({stdout}) => stdout.trimEnd().split("\n")))
    }
    const shift = ref === "workspace:58-63" ? 3 : 0 // D adds three dependencies before the OS pins.
    const changed = (await blobs.get(current)!).slice(start-1+shift,end+shift).join("\n")
    if (changed !== lines.slice(start-1,end).join("\n")) throw Error(`D differs from N: ${ref}`)
  }
  if (end > lines.length) throw Error(`${ref}: ${path} ends at ${lines.length}`)
  if (process.argv.includes("--list")) console.log(`${ref}\t${lines[start - 1].trim()} … ${lines[end - 1].trim()}`)
}
console.log(`${refs.size} distinct ranges in ${blobs.size} pinned blobs`)

// Compare both preset lists to the actual process labels in each plate.
const {board} = await import("./board.ts")
for (const mode of ["4elf","opt3","opt3-pqc"] as const) {
  const svg = board(mode === "opt3" ? "wiring" : mode)
  const labels = [...svg.matchAll(/>([\w-]+-svc)</g)].map(match => match[1]).sort()
  for (const [script, variable] of [["build_services", "PACKAGES"], ["package_apps", "SERVICES"]]) {
    const source = (await blobs.get(`${trees.D[1]}:scripts/${script}.sh`)!).join("\n")
    const entries = source.match(new RegExp(`\\n\\s*${mode}\\)\\s*${variable}=\\(([^)]+)\\)`))
    assert(entries, `${script}: no ${mode} list`)
    assert.deepEqual(labels, entries[1].trim().split(/\s+/).sort(), `${mode} vs ${script}`)
  }
  console.log(`${mode}: ${labels.length} app labels match build and package selections`)
}
