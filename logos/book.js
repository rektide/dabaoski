// Ordinary links to the masters remain usable when opened without scripting.
const $ = (selector) => document.querySelector(selector)
const sheet = $(".sheet")
const dialog = $("dialog")
const stage = $(".stage")
const partner = $("#partner")
const reader = $("#reader-mark")
const marks = [...sheet.querySelectorAll("a")].map((link) => ({
  link,
  slug: link.dataset.name,
  title: link.querySelector("span").textContent,
  image: link.querySelector("img"),
  dark: link.querySelector("img").src.endsWith("-reverse.svg"),
}))

function icon(name) {
  const drawing = document.createElementNS("http://www.w3.org/2000/svg", "svg")
  drawing.setAttribute("aria-hidden", "true")
  const use = document.createElementNS(drawing.namespaceURI, "use")
  use.setAttribute("href", `#${name}`)
  drawing.append(use)
  return drawing
}

function proofSheet() {
  const proof = $('input[name="proof"]:checked').value
  sheet.dataset.proof = proof
  for (const { link, slug, dark, image } of marks) {
    const color = proof === "studio" ? (dark ? "reverse" : "") : proof
    image.src = `${slug}/${slug}${color ? "-" + color : ""}.svg`
    link.href = image.src
  }
}

function pair() {
  const slug = partner.value
  const reverse = $("#white").checked
  $(".signatures").classList.toggle("reverse", reverse)
  for (const figure of document.querySelectorAll(".signatures figure")) {
    const style = figure.dataset.style
    const word = style === "cruise" ? "le Baoski" : "le-baoski"
    const name = `${slug ? slug + "-" : ""}${style}${reverse ? "-reverse" : ""}`
    const width = slug ? 640 : (style === "cruise" ? 520 : 556)
    const folder = slug || "lettering"
    const preview = figure.querySelector("img")
    const [vector, ...rasters] = figure.querySelectorAll("a")
    const label = `${word} · ${style}${slug ? " with " + partner.selectedOptions[0].text : ""}${reverse ? ", reverse" : ""}`
    preview.alt = label
    preview.width = width
    preview.height = width === 556 ? 96 : 128
    vector.href = preview.src = `${folder}/${name}.svg`
    vector.setAttribute("aria-label", `SVG · ${label}`)
    rasters.forEach((link, i) => {
      const size = width * (i + 1)
      link.href = `${folder}/png/${name}-${size}.png`
      link.textContent = `${i ? "" : "PNG "}${size}`
      link.setAttribute("aria-label", `PNG ${size} · ${label}`)
    })
  }
}

function readerKey() {
  for (const link of document.querySelectorAll(".readers a")) {
    const label = link.querySelector("strong").textContent
    const slug = label.toLowerCase().replaceAll(" ", "-")
    link.href = link.querySelector("img").src = `${reader.value}/${reader.value}-${slug}.svg`
    link.setAttribute("aria-label", `${label} · ${reader.selectedOptions[0].text} SVG`)
  }
}

let current = 0
const numbered = (n) => String(n).padStart(2, "0")

function files() {
  const { slug, title, image } = marks[current]
  const file = $('input[name="file"]:checked').value
  stage.dataset.file = file
  const name = `${slug}${file ? "-" + file : ""}`
  $("#preview").src = $("#vector").href = `${slug}/${name}.svg`
  $("#preview").alt = image.alt
  $("#micro").hidden = Boolean(file)
  $("#micro").href = `${slug}/${slug}-micro.svg`
  const png = (size) => `${slug}/png/${name}-${size}.png`
  for (const sample of document.querySelectorAll(".scale img")) sample.src = png(sample.width)
  $(".sizes").replaceChildren(...[16, 32, 64, 128, 256, 512].map((size) => {
    const link = document.createElement("a")
    link.download = ""
    link.href = png(size)
    link.textContent = size
    link.setAttribute("aria-label", `${size} px ${title} PNG`)
    return link
  }))
}

function show(index) {
  current = (index + marks.length) % marks.length
  const { link, title, slug } = marks[current]
  $("#name").textContent = title
  $("#usage").textContent = link.dataset.use
  $("#note").textContent = link.dataset.note
  $("#count").textContent = `${numbered(current + 1)} / ${numbered(marks.length)}`
  if (!dialog.open) {
    const proof = sheet.dataset.proof
    $(`input[name="file"][value="${proof === "studio" ? "" : proof}"]`).checked = true
    dialog.showModal()
  }
  dialog.scrollTop = 0
  files()
  history.replaceState(null, "", `#${slug}`)
}

function route() {
  const index = marks.findIndex(({ slug }) => location.hash === `#${slug}`)
  if (index >= 0) show(index)
  else dialog.close()
}

for (const [index, { link, title, slug }] of marks.entries()) {
  partner.add(new Option(title, slug))
  reader.add(new Option(title, slug))
  link.querySelector("span").append(icon("open"))
  if (typeof dialog.showModal === "function") {
    link.setAttribute("aria-haspopup", "dialog")
    link.addEventListener("click", (event) => {
      if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return
      event.preventDefault()
      show(index)
    })
  }
}
reader.value = "counterpart"
for (const link of document.querySelectorAll(".readers a")) link.append(icon("download"))
for (const controls of document.querySelectorAll("main [hidden]")) controls.hidden = false

$("#marks .switch").addEventListener("change", proofSheet)
$(".pair-controls").addEventListener("change", pair)
reader.addEventListener("change", readerKey)
$("dialog .switch").addEventListener("change", files)
$("#previous").addEventListener("click", () => show(current - 1))
$("#next").addEventListener("click", () => show(current + 1))
$("#close").addEventListener("click", () => dialog.close())
$("#pair").addEventListener("click", () => {
  partner.value = marks[current].slug
  $("#white").checked = stage.dataset.file === "reverse"
  pair()
  dialog.close()
  partner.focus({ preventScroll: true })
})
dialog.addEventListener("close", () => {
  if (!dialog.open && location.hash === `#${marks[current].slug}`) {
    history.replaceState(null, "", location.pathname + location.search)
  }
})
dialog.addEventListener("click", (event) => {
  if (event.target === dialog) dialog.close()
})
dialog.addEventListener("keydown", (event) => {
  if (event.target.matches("input") || event.altKey || event.ctrlKey || event.metaKey) return
  if (event.key === "ArrowLeft") show(current - 1)
  if (event.key === "ArrowRight") show(current + 1)
})
proofSheet()
pair()
readerKey()
if (typeof dialog.showModal === "function") {
  window.addEventListener("hashchange", route)
  route()
}
