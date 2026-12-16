#!/usr/bin/env node
import { readFile, writeFile } from "node:fs/promises"
import { defs, esc, memory, num, topology } from "./draw.ts"
import { loans, wires, type Reading } from "./model.ts"
import { lanes, steps, routes, type Step, type Lane, type Route } from "./flow.ts"
import { receipt, scopeRefs, trees, wiringRefs } from "./source.ts"
import { connections, sheets, type Connection, type Sheet } from "./wiring.ts"
import { board, pivBoard } from "./board.ts"

const local = (file: string) => new URL(file, import.meta.url)
const [style, script, portrait, branding, lettering] = await Promise.all([
  readFile(local("style.css"), "utf8"),
  readFile(local("desk.js"), "utf8"),
  readFile(local("../personas/league/dude.svg"), "base64"),
  readFile(local("../logos/brand.css"), "utf8"),
  readFile(local("../logos/lettering/masthead-reverse.svg"), "base64"),
])
const items = [...connections, ...wires, ...steps, ...loans]
const byId = new Map(items.map(row => [row.id, row]))
if (byId.size !== items.length) throw Error("Duplicate reading")
const jump = (id: string, name?: string) => {
  if (!byId.has(id)) throw Error(`Missing destination: ${id}`)
  return `<a href="#${id}">${esc(name || (id === "legacy" ? "Earlier wiring · L" : byId.get(id)!.title))}</a>`
}
const keys = Object.keys(lanes) as Lane[]
const colors = ["sea","sea","sea","ink","red","red","red","ink","gold","violet","gold","violet"]
const col = (lane: string) => {
  const i = keys.indexOf(lane as Lane)
  if (i < 0) throw Error(lane)
  return i
}
const sender = (s: Step) => lanes[s.edge[0] as Lane]
const receiver = (s: Step) => lanes[s.edge[2] as Lane]
const kinds: Record<string, string> = {
  "!": "blocking call", ":": "reply", ">": "signal", "=": "call + return", ".": "local work", "+": "channel send",
}
function handoff(s: Step) {
  const phrase = s.edge[1] === "." ? sender(s) : `${sender(s)} → ${receiver(s)}`
  return `${phrase} · ${kinds[s.edge[1]]}`
}
const head = `<div class="tracks"><div class="lane-head"><div><b>↓ Read down</b><small>Choose a row to inspect</small></div>
  <div class="lanes">
  ${[["USB",2],["CTAP",3],["Presence",2],["OS",1],["2 apps",2],["2 OS",2]].map(([name,n]) => `<b style="grid-column:span ${n}">${name}</b>`).join("")}
  ${["IRQ","Loop","RX","Work","Main","Main","Mon","Tick","Store","Vault","Keys","TRNG"].map((name,i) =>
    `<span class="${colors[i]}">${name}</span>`).join("")}</div></div>`

// Inline annotations live over unused lanes. A staging state here is a
// deliberate choice for one interleaving, not the length of a captured queue.
const annotations: Record<string,string[]> = {
  receive: ["USB · fido_listener", "Some(envelope)"],
  "irq-in": ["USB · hid_packet", "push_back(report)"],
  rxack: ["USB · fido_listener", "take() → None"],
  enqueue: ["CTAP · mpsc", "UsbPacket → pending_usb"],
  rearm: ["USB · fido_listener", "Some(next envelope)"],
  begin: ["WORKER · active", "true / Pending"],
  arm: ["PRESENCE · active", "true / no latch"],
  receipt: ["OpenSK · start timer", "30 s overall"],
  probe: ["WORKER · wait", "mpsc, not USB driver"],
  inside: ["FIRST POLL", "Pending → recv_usb"],
  sample: ["MONITOR · filter", "triggered = true"],
  notify: ["PRESENCE · latch", "None → Confirmed"],
  callback: ["CTAP · event_sid", "PREV · new scalar"],
  listener: ["CTAP · mpsc", "+ Confirmed"],
  "cancel-post": ["CTAP · mpsc", "+ UsbPacket(CANCEL)"],
  early: ["AFTER POLL · pending_usb", "[CANCEL] · not popped"],
  race: ["AFTER RECV · pending_usb", "[] · CANCEL popped"],
  wake: ["UP / USB", "Ok / no packet"],
  cancel: ["OpenSK · exit", "Err(Canceled)"],
  expire: ["OpenSK · exit", "Err(Timeout)"],
  closed: ["WORKER · active", "false / Pending"],
  transmit: ["USB · fido_tx_queue", "push_back(report)"],
  "tx-irq": ["USB · irq_serviced", "true → false"],
  txack: ["WORKER · TX", "next report or return"],
}

// Follow each schedule separately: e.g. there is no channel wait when
// both events arrive before the pre-poll. Merge identical hatch geometry.
function waits() {
  const blocked = new Map((Object.keys(routes) as Route[]).map(route => [route, new Set<string>()]))
  return (s: Step, positions: number[]) => {
    const bands = new Map<string, Route[]>()
    for (const route of s.routes) {
      const waiting = blocked.get(route)!
      for (const [n, key] of keys.entries()) {
        const before = waiting.has(key)
        if (s.waits.includes(`+${key}`)) waiting.add(key)
        if (s.waits.includes(`-${key}`)) waiting.delete(key)
        const after = waiting.has(key)
        if (!before && !after) continue
        const geom = `x="${positions[n]-6}" y="${before ? 0 : 28}" width="12" height="${before && after ? 56 : 28}"`
        if (!bands.has(geom)) bands.set(geom, [])
        bands.get(geom)!.push(route)
      }
    }
    return [...bands].map(([geom, paths]) =>
      `<rect class="pause" ${geom}${paths.length === s.routes.length ? "" : ` data-routes="${paths.join(" ")}"`}/>`).join("")
  }
}
function timing() {
  const positions = keys.map((_, i) => 30 + i * 60)
  const bands = waits()
  let chapter = ""
  return head + steps.map((s, i) => {
    const [a, op, b] = s.edge
    const x = positions[col(a)], y = positions[col(b)]
    const sign = Math.sign(y - x)
    const color = colors[col(a === "W" ? b : a)]
    const section = s.chapter === chapter ? "" : `<div class="chapter" data-routes="${s.chapter[0] === "F" ? "touch early" : ""}">${esc(s.chapter)}</div>`
    chapter = s.chapter
    const annotation = annotations[s.id]
    const lines = positions.map((x,j) => `<path d="M${x} 0v56" class="rail ${j === 3 ? "worker" : ""}"/>`).join("")
    const arrow = op === "." ? `<path class="arrow ${color}" d="M${x} 19h19v18h-18" marker-end="url(#tip-${color})"/>`
      : `<path class="arrow ${color} ${op === ":" ? "back" : op === ">" ? "post" : ""}"
          d="M${x} ${op === "=" ? 21 : 28}H${y - 3 * sign}" marker-end="url(#tip-${color})"/>
         ${op === "=" ? `<path class="arrow back ${color}" d="M${y} 36H${x + 3 * sign}" marker-end="url(#tip-${color})"/>` : ""}`
    const point = op === "+" ? `<rect x="${x-5}" y="23" width="10" height="10" class="pin ${color}"/>`
      : `<circle class="pin ${color}" cx="${x}" cy="${op === "=" ? 21 : op === "." ? 19 : 28}" r="5"/>`
    return section + `<a class="step" href="#${s.id}" data-pick="${s.id}" data-routes="${s.routes.join(" ")}" aria-label="${esc(`${num(i+1)} ${s.title}. ${handoff(s)}. ${s.signal}`)}">
      <span class="action"><b>${num(i+1)}</b><span>${esc(s.title)}<small>${esc(s.signal)}</small></span></span>
      <svg aria-hidden="true" viewBox="0 0 720 56" preserveAspectRatio="none">${lines}${bands(s, positions)}${arrow}${point}</svg>
      ${annotation ? `<small class="stamp ${color}"><b>${annotation[0]}</b>${annotation[1]}</small>` : ""}
    </a>`
  }).join("") + "</div>"
}
function citations(refs: string) {
  return `<ul class="refs">${refs.split(" ").map(key => {
    const { tree, revision, path, start, end, url } = receipt(key)
    const name = `<b>${tree}</b> ${path}<strong>:${start}–${end}</strong>`
    return `<li title="${revision}">${url ? `<a href="${url}">${name} ↗</a>` : name}</li>`
  }).join("")}</ul>`
}
function reading(row: Reading, i: number, section: string) {
  const flow = "edge" in row ? row as Step : null
  const plate = "sheets" in row ? row as Connection : null
  const maps = plate?.sheets ?? (section === "Wiring" ? ["legacy"] : [])
  const links = [...new Set([...(flow ? [flow.via] : []), ...row.links.split(" ").filter(Boolean)])]
  const route = flow && flow.routes.length < 5 ? flow.routes.map(key => routes[key][0]).join(" / ") : ""
  const aliases = (plate ? plate.sheets.slice(1) : (flow?.routes || Object.keys(routes))).filter(key => key !== "touch")
    .map(key => `<span class="alias" id="${row.id}~${key}"></span>`).join("")
  return `${aliases}<article id="${row.id}" data-section="${section}" data-sheets="${maps.join(" ")}" tabindex="-1">
    <p class="locator">${section} ${num(plate?.number ?? i+1)} · ${plate ? "D" : "earlier L"}${flow ? ` · ${handoff(flow)}` : ""}</p>
    <h3>${jump(row.id, row.title)}</h3>
    ${plate ? `<small class="variant editions">${plate.sheets.map(s => sheets[s][0]).join(" / ")}</small>` : ""}
    ${route ? `<small class="variant">${route}</small>` : ""}
    <code class="signal">${esc(row.signal)}</code>
    ${["early", "race"].includes(row.id) ? `<table class="comparison ${row.id}">
      <caption>Same inbox: confirmation, then Cancel</caption>
      <thead><tr><th scope="col">Test</th><th scope="col">${jump("early","Before poll")}</th><th scope="col">${jump("race","Inside recv")}</th></tr></thead>
      <tbody>${[
        ["First poll","Confirmed","Pending"],
        ["USB pop","skipped","Cancel"],
        ["Post-poll","skipped","Confirmed"],
        ["OpenSK","continue","abort · 2d"],
      ].map(([name, a, b]) => `<tr><th scope="row">${name}</th><td>${a}</td><td>${b}</td></tr>`).join("")}</tbody>
      </table>` : ""}
    <p>${esc(row.body)}</p><p>${esc(row.state)}</p>
    <div class="related">${links.map(id => jump(id)).join("")}</div>
    <h4>Source lines</h4>${citations(row.refs)}
  </article>`
}
const plates = { wiring: board("wiring"), "opt3-pqc": board("opt3-pqc"), "4elf": board("4elf"), piv: pivBoard(), legacy: topology() }
const sheetIds = Object.keys(sheets) as Sheet[]
const views = [
  ["wiring","Wiring",sheets.wiring[1], "D · 90dab07c", sheetIds.map(key =>
    `<div class="plate" data-sheet="${key}"><h3>${sheets[key][1]}</h3>${plates[key]}</div>`).join("")],
  ["receive","Execution","Sign in with an existing key", "GetAssertion · four apps · f9d848c7", timing()],
  ["loan","Page loan","What moves when Crypto signs?", "RV32 · fixed SignWire · offsets in bytes", memory()],
]
const guide = `<section id="notes" tabindex="-1"><h2>Reading the source</h2>
  <p>Dabaoski is a FIDO authenticator for the Baochip-1x Dabao. The wiring plates compare source configurations. Execution and Page loan reconstruct one possible sign-in in an earlier revision. These are not captures of a running device.</p>
  <div class="related"><a href="#text-wiring">Current wiring</a><a href="#text-legacy">Earlier wiring</a><a href="#text-execution">Execution</a><a href="#text-loan">Page loan</a></div>
  <h3>Current wiring · D</h3>
  <p>${jump("wiring","Seven apps")} is the opening drawing. ${jump("4elf","Four")} is the scripts’ default. ${jump("opt3-pqc","Eight")} adds a PQC server. ${jump("piv","PIV")} is separate. Heavy outlines are address spaces; ◆ marks a named server and its name lookup limit, ◇ an anonymous server. Solid arrows show calls or local paths, dots are posts, dashes are replies. These are selected routes, not a boot sequence.</p>
  <p><b>D</b> is a local working snapshot of <b>N</b> plus later work. Public N links cite matching lines, except for the explicitly contrasted fixed codecs and lockfile. N’s root manifest selects Google OpenSK <b>G</b> but its services lock still lists <b>O</b>. D’s lock selects G, and its Store and Crypto use rkyv. Xous <b>X</b> is the stock OS pin for both eras.</p>
  ${citations(wiringRefs)}
  <h3>Earlier sign-in · L</h3>
  <p><b>Working example.</b> The client supplies a valid, wrapped 241-byte ES256 credential ID in an allow list on an allocated channel. No resident records, no extensions, no UV requirement, a fresh presence check, a pre-existing master record and successful IPC unless noted. The scenario starts at the last inbound report. One quiet slice precedes the decisive slice. The drawings compress repeated reports, log traffic, timer reads and internal scheduling.</p>
  <h3>Five possible schedules</h3><ul>${Object.values(routes).map(([name,id,desc]) =>
    `<li>${jump(id,name)} — ${desc}</li>`).join("")}</ul>
  <p>Read the numbered rows in order, following only the rows marked for your schedule. Numbers are stable across alternatives. The shaded bars track selected waits; a gap does not assert CPU occupancy. MPSC arrows end at the worker’s inbox. The public and private servers in the map are classified by directory registration, not by a security guarantee.</p>
  <h3>Revision key</h3>
  <dl>${Object.entries(trees).map(([tree, [name, hash]]) =>
    `<dt>${tree} · ${name}</dt><dd><code>${hash}</code></dd>`).join("")}</dl>
  <p><b>L</b> supplies ${jump("legacy","earlier wiring")}, Execution and Page loan, with OpenSK <b>O</b>. Its separate services manifest lacks two inherited workspace dependencies (signal and HID keepalive). <b>W</b> supplies those entries and changes Store and Crypto to rkyv buffers. Do not apply L’s offsets to W or D. Stock USB uses its own serialized wrapper even at L.</p>
  <p>Source links open pinned lines. Unlinked D and W paths start at the firmware repository root. Read with <code>git show REV:PATH | nl -ba</code> in the original checkout; those local snapshots may not travel with a clone.</p>
  <p><b>Evidence limit.</b> The project reports discoverable credentials surviving reboot on X6PKYD. The example here is non-discoverable. The host tests use substituted services; the cancellation fixture uses registration, not a concurrent Cancel and PB12 sample. The mixed results here are deductions from branch ordering. No device, account, browser ceremony or measurement was used to derive them.</p>
  ${citations(scopeRefs)}
  ${[connections, wires, steps, loans].map((list,i) => `<h2 id="text-${["wiring","legacy","execution","loan"][i]}">${["Wiring · D","Earlier wiring · L","Execution · L","Page loan · L"][i]}</h2>`+
    list.map((row,n) => reading(row,n,views[Math.max(0,i-1)][1])).join("")).join("")}</section>`

const html = `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Xous wiring and execution · Dabaoski</title>
<meta name="description" content="Compare four, seven and eight Xous apps on Dabao. Explore separate PIV wiring and an earlier GetAssertion with five possible schedules.">
<style>${branding}\n${style}</style></head><body>
${defs}
<header>
  <a class="brand-lockup" href="../afterglow/index.html"><img class="brand-dude" width="144" height="144" alt="" src="data:image/svg+xml;base64,${portrait}"><img class="brand-signature" alt="The Little Dabaoski" width="280" height="82" src="data:image/svg+xml;base64,${lettering}"></a>
  <h1>Xous</h1>
  <nav aria-label="Views">${views.map(([id,name],i) => `<a href="#${id}"><span>0${i+1}</span> ${name}</a>`).join("")}<a href="#notes">Text &amp; sources</a></nav>
</header>
<main>
${views.map(([id,name,title,description,drawing],i) => `<section class="view" data-view="${name}">
  <div class="mast"><div><h2>${title}</h2><p>${i === 0 ? `<a id="edition" href="#notes">Wiring snapshot ${description}</a>` : `${description} · <a href="#notes">earlier source model L</a>`}</p></div>
  <div class="tools enhanced">${i===1 ? `<label for="route">Schedule</label><select id="route">${Object.entries(routes).map(([v,[n,target,info]]) => `<option value="${v}" data-target="${target}" data-info="${esc(info)}">${n}</option>`).join("")}</select>` : ""}
    ${i !== 1 ? `<button type="button" class="fit" aria-pressed="false">Fit all</button>` : ""}
    <button type="button" class="zoom" aria-pressed="false">Enlarge</button></div></div>
  ${i===1 ? `<div class="scenario">
    <p>Start at the last USB report. The host supplies a matching ES256 credential ID in its allow list and asks for touch, without user verification or extensions.</p>
    <p><b>Selected schedule</b> <span class="schedule">${routes.touch[2]}</span></p>
  </div>
  <div class="jumpbar enhanced"><label for="stage">Jump</label><select id="stage"></select><span>Read down · order, not elapsed time</span></div>` : ""}
  ${i===1 ? `<noscript>Touch schedule shown. <a href="#notes">Compare all five outcomes in the text edition.</a></noscript>` : ""}
  ${i===0 ? `<div class="plates"><div class="switches">${sheetIds.map(key => `<a href="#${key}" data-map="${key}">${sheets[key][0]}</a>`).join("")}</div>
    <div class="enhanced"><label for="inspect">Inspect</label><select id="inspect"></select><button class="read-note" type="button">Note ↓</button></div></div>` : ""}
  <div class="canvas" role="region" tabindex="0" aria-label="${name} drawing, scroll to explore">${drawing}</div>
  <div class="legend">${[
    `<span>◆ named server</span><span>◇ anonymous</span><span>→ call / local path</span><span>⇢ post</span><span>– – return</span>`,
    `<span>● send</span><span>▪ mpsc</span><span>⇄ folded calls</span><span>– – reply</span><span>··· signal</span><span><i></i> selected wait</span>`,
    `<span>R/W read + write</span><span>S lent</span><span>PTE page-table entry</span><span>n DER length</span>`,
  ][i]}<span class="hint">Pan to read →</span></div>
</section>`).join("")}
<aside class="enhanced" aria-label="Selected event">
  <div class="controls"><a id="prev" aria-label="Previous step">←</a><a id="next" aria-label="Next step">→</a><span id="count"></span><a id="pin">Permalink</a></div>
  <div id="detail" tabindex="0" role="region" aria-label="Inspection notes"></div>
  <div class="foot"><a href="#notes">Revision key</a><span>Source, not a trace</span></div>
</aside>
${guide}
</main>
<div class="sr" role="status" aria-atomic="true"></div>
<script>${script}</script></body></html>
`.replace(/^[ \t]+$/gm, "")
if (process.argv.includes("--check")) {
  if (await readFile(local("index.html"), "utf8") !== html) throw Error("Stale Xous diagram output")
} else {
  await writeFile(local("index.html"), html)
}
