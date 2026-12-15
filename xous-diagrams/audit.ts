// Optional author-side check, never loaded by the page. Run in this checkout.
import { execFile } from "node:child_process"
import { homedir } from "node:os"
import { promisify } from "node:util"
import { steps } from "./flow.ts"
import { wires, loans } from "./model.ts"
import { receipt, scopeRefs } from "./source.ts"

const git = promisify(execFile)
const home = homedir()
const roots = {
  L: `${home}/src/le-baoski`, W: `${home}/src/le-baoski`,
  X: `${home}/.cargo/git/checkouts/xous-core-fe73b1af4be67acf/ce9a96e`,
  O: `${home}/.cargo/git/checkouts/opensk-0a2c4f85a2175b2a/46a7593`,
}
const blobs = new Map<string, Promise<string[]>>()
const refs = new Set([...wires, ...steps, ...loans, {refs: scopeRefs}].flatMap(row => row.refs.split(" ")))
for (const ref of refs) {
  const { tree, revision, path, start, end } = receipt(ref)
  const object = `${revision}:${path}`
  if (!blobs.has(object)) {
    blobs.set(object, git("git", ["-C", roots[tree], "show", object]).then(({stdout}) => stdout.trimEnd().split("\n")))
  }
  const lines = await blobs.get(object)!
  if (end > lines.length) throw Error(`${ref}: ${path} ends at ${lines.length}`)
  if (process.argv.includes("--list")) console.log(`${ref}\t${lines[start - 1].trim()} … ${lines[end - 1].trim()}`)
}
console.log(`${refs.size} distinct ranges in ${blobs.size} pinned blobs`)
