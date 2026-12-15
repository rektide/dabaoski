// Each plate has a 460 × 312 drawing area. Text coordinates are baselines.
export type Plate = {
  id: string
  title: string
  status: string
  caption: string
  description: string
  sources: string[]
  pair: string
  drawing: string
}

export const esc = (value: string) => value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;")
export const text = (x: number, y: number, value: string, style = "", anchor = "middle") =>
  `<text x="${x}" y="${y}" text-anchor="${anchor}" class="${style}">${esc(value)}</text>`
export const left = (x: number, y: number, value: string, style = "") => text(x, y, value, style, "start")
export const right = (x: number, y: number, value: string, style = "") => text(x, y, value, style, "end")
export const box = (x: number, y: number, width: number, height: number, style = "paper edge", r = 0) =>
  `<rect x="${x}" y="${y}" width="${width}" height="${height}" rx="${r}" class="${style}"/>`
export const path = (d: string, style = "wire") => `<path d="${d}" class="${style}"/>`
export const dot = (x: number, y: number, r = 4, style = "ink") =>
  `<circle cx="${x}" cy="${y}" r="${r}" class="${style}"/>`
export const repeat = (n: number, draw: (i: number) => string) => Array.from({length: n}, (_, i) => draw(i)).join("\n")
export const group = (x: number, y: number, body: string) => `<g transform="translate(${x} ${y})">${body}</g>`

// Keep arrowheads as local geometry. No marker URLs, fragment IDs or global defs.
export function arrow(x: number, y: number, X: number, Y: number, style = "request") {
  const angle = Math.atan2(Y - y, X - x)
  const color = style.includes("reply") ? "return" : style.includes("request") ? "signal" : "ink"
  const tail = `M${x} ${y}L${X - 8 * Math.round(Math.cos(angle))} ${Y - 8 * Math.round(Math.sin(angle))}`
  return path(tail, style) + `<g transform="translate(${X} ${Y}) rotate(${Math.round(angle * 180 / Math.PI)})">${path("M0 0L-12 -6V6Z", color)}</g>`
}

export function panel(x: number, y: number, w: number, name: string, detail: string, style = "paper") {
  return box(x, y, w, 64, `${style} edge`, 5) + text(x+w/2, y+26, name, "label") + text(x+w/2, y+49, detail, "note")
}

export function lanes(a: string, b: string) {
  return box(18, 16, 148, 38, "wash edge", 19) + text(92, 42, a, "label") +
    box(294, 16, 148, 38, "shade edge", 19) + text(368, 42, b, "label") +
    path("M92 54V290 M368 54V290", "rule dash")
}

export function message(y: number, label: string, back = false, style = "") {
  return text(230, y-10, label, style || "code") +
    (back ? arrow(368, y, 92, y, "reply") : arrow(92, y, 368, y)) +
    dot(back ? 368 : 92, y, 4, back ? "return" : "signal")
}

export function plateSvg(plate: Plate, css = "") {
  return `<svg xmlns="http://www.w3.org/2000/svg" class="lb-plate" viewBox="0 0 460 312" role="img">
<title>${esc(plate.title)}</title>
<desc>${esc(plate.description)}</desc>
${css ? `<style>\n${css}</style>\n` : ""}${box(0, 0, 460, 312, "paper")}
${plate.drawing}
</svg>`
}
