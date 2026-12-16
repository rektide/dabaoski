import { copyFile, glob, mkdir, mkdtemp, readFile, rename, rm, stat, writeFile } from "node:fs/promises"
import { dirname, join, relative } from "node:path"
import { fileURLToPath } from "node:url"

const repo = fileURLToPath(new URL("../", import.meta.url))
const pinout = ["index", "presence", "sign-in", "waiting", "wrapped"]
const pages = [
  "afterglow/index.html",
  ...pinout.map(slug => `pinout/${slug}.html`),
  "xous-diagrams/index.html",
  "diagrams/index.html",
  "use-gpu/index.html",
]
const assets = [
  "afterglow/art/backdrop.webp",
  "afterglow/art/tailwind-red.webp",
  "afterglow/board.webp",
  "afterglow/lock.webp",
  "afterglow/navigation.css",
  "afterglow/room.css",
  "afterglow/room.js",
  "afterglow/selvedge.webp",
  "afterglow/stage.js",
  "afterglow/xous-flow.webp",
  "dabao/branded.glb",
  "dabao/branded.svg",
  "dabao/presence.svg",
  "dark-frames/tailwind.webp",
  "diagrams/book.css",
  "diagrams/book.js",
  "diagrams/palettes.css",
  "diagrams/plate.css",
  "hardware/padlock.glb",
  "logos/brand.css",
  "logos/lettering/masthead-reverse.svg",
  "logos/lettering/masthead.svg",
  "personas/league/donny-small.svg",
  "personas/league/donny.svg",
  "personas/league/dude-small.svg",
  "personas/league/dude.svg",
  "personas/league/walter-small.svg",
  "personas/league/walter.svg",
  "pinout/binding.svg",
  "pinout/pile.css",
  "pinout/print.css",
  "rug/dabao-pile.webp",
  "rug/dusk-switchback.webp",
  "rug/foil-kilim.webp",
  "rug/loom-royal-bus.svg",
  "rug/noir-interchange.webp",
  "rug/pile.webp",
  "rug/selvedge.webp",
  "spare/studio-seven-ten.webp",
  "tailwind/grain.svg",
  "tailwind/weave.svg",
  "type/dm-sans/LICENSE",
  "type/dm-sans/files/dm-sans-latin-wght-normal.woff2",
  "type/fraunces/LICENSE",
  "type/fraunces/files/fraunces-latin-full-italic.woff2",
  "type/fraunces/files/fraunces-latin-full-normal.woff2",
  "use-gpu/boot.js",
  "use-gpu/notices.txt",
  "use-gpu/scenes/gpu.js",
  "use-gpu/scenes/notices.txt",
  "use-gpu/stills/board.webp",
  "use-gpu/stills/ink.webp",
  "use-gpu/stills/socket.webp",
  "use-gpu/studio.css",
  "use-gpu/viewer.js",
  "use-gpu/webgl.js",
  "white-russian/dusk-bside.webp",
  "white-russian/foil-cold-boot.webp",
]

const scratch = join(repo, ".test-agent/wisp")
await mkdir(scratch, { recursive: true })
const work = await mkdtemp(join(scratch, "build-"))

try {
  const site = join(work, "site")
  const plates = await Array.fromAsync(glob("diagrams/[A-J][1-4].svg", { cwd: repo }))
  for (const file of [...assets, ...plates]) {
    const target = join(site, file)
    await mkdir(dirname(target), { recursive: true })
    await copyFile(join(repo, file), target)
  }
  for (const page of pages) {
    let html = await readFile(join(repo, page), "utf8")
    // These links point to secondary exhibits and authoring notes outside this edition.
    html = html
      .replace(/^[ \t]*<a\b[^>]* href="(?:\.\.\/index\.html#(?:artwork|dabao-pile)|scenes\/index\.html#cycle)"[^>]*>.*?<\/a>\n/gm, "")
      .replace(/<a href="README\.md">[^<]*<\/a> · /g, "")
    const target = join(site, page)
    await mkdir(dirname(target), { recursive: true })
    await writeFile(target, html)
    if (page === "afterglow/index.html") {
      // Serve Afterglow at / and its existing URL. Keep every path relative so
      // both versions also work under Wisp's handle/site preview path.
      const homepage = html.replace(/(\s(?:src|href)=")(?!#|[a-z]+:|\/)([^"]+)"/gi,
        (_, attribute, path: string) =>
          `${attribute}${path.startsWith("../") ? path.slice(3) : `afterglow/${path}`}"`)
      await writeFile(join(site, "index.html"), homepage)
    }
  }

  const files = ["index.html", ...pages, ...assets, ...plates]
  const published = new Set(files)
  const preview = new URL("https://example.invalid/preview/site/")
  const textFiles = files.filter(file => /\.(html|css|svg)$/.test(file))
  await Promise.all(textFiles.map(async file => {
    const text = await readFile(join(site, file), "utf8")
    const links = text.matchAll(/\s(?:href|src|data-src)="([^"]+)"|url\(\s*["']?([^"')\s]+)/g)
    for (const [, attribute, cssUrl] of links) {
      const link = attribute ?? cssUrl
      if (!link || /^(?:#|https?:|data:|mailto:)/i.test(link)) continue
      const target = new URL(link, new URL(file, preview))
      const path = decodeURIComponent(target.pathname.slice(preview.pathname.length))
      if (!target.href.startsWith(preview.href) || !published.has(path)) {
        throw new Error(`${file}: ${link} is outside the public package`)
      }
    }
  }))
  const sizes = await Promise.all(files.map(async file => (await stat(join(site, file))).size))
  const bytes = sizes.reduce((total, size) => total + size, 0)
  if (files.length > 1000 || bytes > 300_000_000 || sizes.some(size => size > 200_000_000)) {
    throw new Error("Public package exceeds Wisp's documented limits before compression")
  }
  const release = await mkdtemp(join(scratch, "release-"))
  await rename(site, join(release, "site"))
  console.error(`Packaged ${files.length} files (${(bytes / 1_000_000).toFixed(1)} MB)`)
  console.log(relative(repo, join(release, "site")))
} finally {
  await rm(work, { recursive: true, force: true })
}
