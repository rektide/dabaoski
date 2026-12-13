import assert from "node:assert/strict"
import { mkdir, writeFile } from "node:fs/promises"
import { join } from "node:path"
import { generateCem } from "@wc-toolkit/cem-generator"
import { litPlugin } from "@wc-toolkit/cem-generator-lit"
import { scratch } from "./pack.ts"

const manifest = generateCem({
  tsConfigPath: join(import.meta.dirname, "tsconfig.json"),
  include: ["scene.ts"],
  plugins: [litPlugin()],
})
const declaration = manifest.modules.flatMap(module => module.declarations ?? [])
  .find(item => item.kind === "class" && "customElement" in item && item.customElement && item.tagName === "post-scene")
assert.ok(declaration, "Lit CEM must discover post-scene through SignalWatcher")
assert.ok("cssProperties" in declaration
  && declaration.cssProperties?.some(property => property.name === "--travel"))

await mkdir(scratch, { recursive: true })
await writeFile(join(scratch, "custom-elements.json"), JSON.stringify(manifest, null, 2) + "\n")
console.log("CEM: post-scene")
