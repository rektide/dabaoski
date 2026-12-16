import { loans, wires } from "./model.ts"

export const esc = (s: string) => s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;")
export const num = (n: number) => String(n).padStart(2, "0")
export const text = (x: number, y: number, value: string, cls = "label", align = "start") =>
  `<text x="${x}" y="${y}" class="${cls}" text-anchor="${align}">${esc(value)}</text>`
const center = (x: number, y: number, value: string, cls = "label") => text(x, y, value, cls, "middle")
const box = (x: number, y: number, w: number, h: number, cls = "unit", r = 4) =>
  `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" class="${cls}"/>`
const line = (d: string, cls = "trace") => `<path d="${d}" class="${cls}"/>`
const arrow = (d: string, ink = "ink", style = "") =>
  `<path d="${d}" class="arrow ${ink} ${style}" marker-end="url(#tip-${ink})"/>`
const mark = (x: number, y: number, n: number) =>
  `<circle cx="${x}" cy="${y}" r="15" class="index"/>${center(x, y + 5, num(n), "digits")}`
const group = (id: string, drawing: string) => {
  const item = [...wires, ...loans].find(row => row.id === id)!
  return `<a href="#${id}" data-pick="${id}" aria-label="${esc(item.title)}"><title>${esc(item.title)}</title>${drawing}</a>`
}
const label = (x: number, y: number, value: string, cls = "minor") => text(x, y, value, cls)
const title = (x: number, y: number, value: string) => text(x, y, value, "node-title")
const process = (x: number, y: number, w: number, h: number, name: string, ink: string) =>
  box(x, y, w, h, `process ${ink}`, 7) + title(x + 14, y + 27, name)
const dot = (x: number, y: number, ink: string) => `<circle cx="${x}" cy="${y}" r="5" class="pin ${ink}"/>`
const panel = (x: number, y: number, w: number, h: number, color: string) =>
  box(x, y, w, h, `node ${color}`, 4)

export const defs = `<svg aria-hidden="true" class="defs" width="0" height="0"><defs>
  ${["ink", "sea", "red", "gold", "violet"].map(ink =>
    `<marker id="tip-${ink}" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="5" markerHeight="5" orient="auto-start-reverse"><path class="pin ${ink}" d="M0 0L10 5L0 10Z"/></marker>`).join("")}
  <pattern id="hatch" patternUnits="userSpaceOnUse" width="6" height="6">
    <path d="M-1 1L1 -1 M0 6L6 0 M5 7L7 5" stroke="#83919d" stroke-width="1.4"/>
  </pattern>
  </defs></svg>`

export function topology() {
  return `<svg class="blueprint" viewBox="0 0 1120 804" role="group" aria-label="Address spaces and message routes. Select a numbered connection to inspect.">
  <title>Four application processes and six base services on Dabao</title>
  ${group("ports",
    box(14, 14, 225, 73, "process ink") + mark(37, 37, 2) + title(61, 43, "xous-names") +
    label(30, 68, "name → SID → local CID"))}
  ${group("startup",
    panel(285, 14, 502, 73, "ink") + mark(310, 38, 3) + title(335, 44, "CTAP main · before spawning") +
    label(302, 69, "USB status → Store.Init → Presence → Crypto.init") +
    arrow("M285 35H241", "ink") + arrow("M239 63H283", "ink", "back") +
    arrow("M536 87V112", "ink"))}
  ${group("services", box(834, 14, 272, 73, "process ink") + title(849, 43, "xous-log") + label(849, 68, "init_wait · all four apps"))}
  ${group("reader", process(14, 115, 225, 337, "usb-bao1x", "sea"))}
  ${group("inbox", process(285, 115, 502, 337, "baosk-ctap-svc", "ink"))}
  ${group("monitor", process(834, 115, 272, 337, "baosk-presence-svc", "red"))}
  ${label(770, 142, "3 THREADS", "caps end")}
  ${group("reader",
    panel(28, 162, 197, 86, "sea") + mark(48, 184, 5) + title(70, 190, "USB loop") +
    label(41, 213, "fido_listener") + label(41, 234, "or fido_rx_queue") +
    panel(28, 306, 197, 85, "sea") + title(41, 331, "IRQ context") +
    label(41, 353, "hid_packet · RX") + label(41, 375, "fido_tx_queue · TX") +
    arrow("M59 305V250", "sea", "post") + arrow("M197 249V304", "sea") +
    center(128, 272, "768 ↑    ↓ SW", "minor") + center(128, 290, "IRQ bridge", "brief") +
    arrow("M126 421V392", "sea") + center(126, 443, "FROM HOST · HID 64 B", "caps") +
    panel(301, 162, 174, 86, "sea") + title(315, 188, "RX thread") +
    label(315, 213, "u2f_wait_") + label(315, 233, "incoming()") +
    arrow("M301 179H227", "sea") + center(262, 171, "129", "tag sea") +
    arrow("M225 227H299", "sea", "back") + center(263, 218, "RxAck", "tag sea") +
    arrow("M301 384H257V257H218V250", "sea") + center(272, 376, "TX", "tag sea"))}
  ${group("reverse",
    panel(596, 162, 175, 86, "red") + mark(617, 184, 4) + title(639, 190, "Main") +
    label(609, 215, "◇ event_sid") + label(609, 235, "receive_message") +
    arrow("M848 184H773", "red", "post") + center(810, 174, "PREV", "tag red") +
    arrow("M771 226H846", "red") + center(810, 216, "4+SID", "tag red"))}
  ${group("inbox",
    arrow("M387 248V278H518", "sea") + arrow("M684 248V278H555", "red") +
    center(447, 270, "UsbPacket", "tag sea") + center(622, 270, "Presence", "tag red") +
    box(517, 260, 38, 34, "queue") + line("M524 269H548 M524 277H548 M524 285H548", "queue-lines") +
    center(536, 238, "mpsc", "tag") + arrow("M536 294V310") +
    panel(301, 312, 470, 124, "ink") + mark(325, 336, 6) + title(348, 342, "Worker · OpenSK + BaoskEnv") +
    label(320, 367, "MuxConsumer  { pending_usb, check_active,") +
    label(320, 387, "               presence_outcome }") +
    label(320, 417, "StoreClient   RemoteCrypto   PresenceClient", "minor strong") +
    arrow("M771 355H816V265H871V253", "red") + text(804, 344, "UP", "tag red", "middle"))}
  ${group("monitor",
    panel(848, 162, 244, 90, "red") + title(861, 188, "Main · ◆ SID · 1") + mark(1070, 184, 7) +
    label(860, 213, "listener_cid → CTAP") + label(860, 234, "cmd_cid → monitor") +
    arrow("M918 252V338", "red", "post") + arrow("M1022 340V254", "red", "post") +
    center(890, 297, "cmd", "tag red") + center(1052, 297, "PREV", "tag red") +
    panel(848, 340, 244, 96, "red") + title(862, 365, "Monitor · native thread") +
    label(861, 388, "◇ cmd_sid  ·  filter") + label(861, 410, "server_cid → main"))}
  ${group("storage",
    process(285, 502, 240, 118, "baosk-store-svc", "gold") + mark(501, 524, 9) +
    label(300, 551, "◆ named SID · 1") + label(300, 575, "EncryptedPersist") + label(300, 598, "Wasefire → slots") +
    arrow("M366 436V500", "gold") + arrow("M391 502V438", "gold", "back") +
    label(402, 479, "Find · Insert", "tag gold") +
    arrow("M344 620V634H204V656", "gold") + arrow("M451 620V656", "gold"))}
  ${group("crypto",
    process(547, 502, 240, 118, "baosk-crypto-svc", "violet") + mark(762, 524, 10) +
    label(562, 551, "◆ named SID · 1") + label(562, 575, "CryptoVault · Zkn") + label(562, 598, "SHA → ComboHash") +
    arrow("M569 436V500", "violet") + arrow("M593 502V438", "violet", "back") +
    label(606, 479, "CBC · RNG · Sign", "tag violet") +
    arrow("M591 620V646H273V656", "violet") + arrow("M691 620V656", "violet"))}
  ${group("peripheral",
    panel(834, 502, 272, 118, "red") + mark(858, 525, 8) + title(882, 531, "BIO core · PB12") +
    label(851, 558, "drive low → input → rise") + label(851, 602, "FIFO 3 · cycle delta") +
    line("M853 578h32v-12h15v12h58q23 0 35 -12h21v12h70", "wave red") +
    arrow("M911 502V438", "red") + label(924, 480, "SFR_RXF3", "tag red") +
    arrow("M763 658V633H862V622", "ink"))}
  ${group("services",
    box(14, 658, 315, 67, "process ink") + title(29, 683, "keystore") + label(29, 708, "domain oracle · RRAM I/O") +
    box(356, 658, 431, 67, "process ink") + mark(381, 681, 11) + title(405, 687, "bao1x-hal-service") +
    label(372, 711, "TRNG manager · BIO setup · preemption") +
    box(834, 658, 272, 67, "process ink") + title(849, 683, "xous-ticktimer") + label(849, 708, "SleepMs · alarm IRQ") +
    arrow("M1092 397H1114V640H1051V656", "ink") + label(963, 647, "20 ms", "tag"))}
  ${group("kernel", box(14, 744, 1092, 48, "kernel") + mark(39, 768, 12) +
    text(66, 774, "Xous kernel", "node-title white") +
    label(244, 773, "connection map → server queue    /    sender → PID:TID    /    PTEs    /    IRQ dispatch", "minor white"))}
  ${group("legacy", box(14, 502, 245, 118, "key") + mark(38, 525, 1) + title(62, 531, "Read the routes") +
    label(29, 556, "◆ named   ◇ private") + label(29, 578, "→ call    ⇢ post") + label(29, 601, "1 = named client cap"))}
  </svg>`
}

export { arrow, box, center, label, line, mark, panel, process, title }

// A single sign frame at three scales: page tables, physical extent, and
// field-level enlargement. Byte coordinates are half-open throughout.
export function memory() {
  const table = [
    ["pack", "Encode", "A   valid · R/W", "request", "—   absent", "ink"],
    ["lend", "Send", "A   invalid · S", "request", "B   valid · R/W", "violet"],
    ["dispatch", "Dispatch", "A   invalid · S", "reply", "B   valid · R/W", "violet"],
    ["restore", "Return", "A   valid · R/W", "reply", "B   unmapped", "sea"],
    ["cleanup", "Drop", "A   unmapped", "unmapped here", "B   unmapped", "ink"],
  ]
  const start = 66, width = 988
  const byte = (n: number) => start + n * width / 4096
  const detail = (n: number) => start + n * width / 160
  const span = (a: number, b: number, y: number, ink: string, name: string) =>
    panel(detail(a), y, detail(b) - detail(a), 39, ink) +
    (name ? center((detail(a) + detail(b)) / 2, y + 25, name, "minor strong") : "")
  return `<svg class="blueprint memory" viewBox="0 0 1120 816" role="group" aria-label="The signing loan: source and destination mappings and byte offsets">
  <title>SignEcdsa256 · mapping history and fixed-layout codec at L</title>
  ${group("loan", mark(34, 31, 1) + title(60, 37, "Mapping history") + label(310, 36, "A · CTAP PTE", "caps") +
    label(564, 36, "F · FRAME", "caps") + label(829, 36, "B · CRYPTO PTE", "caps"))}
  ${table.map(([id, name, a, f, b, ink], i) => {
    const y = 53 + i * 54
    const connected = i === 1 || i === 2
    return group(id, box(14, y, 1092, 50, "history") + mark(37, y + 25, i + 2) + title(62, y + 31, name) +
      panel(216, y + 5, 228, 40, connected || i === 4 ? "off" : ink) + center(330, y + 31, a, "minor strong") +
      panel(797, y + 5, 256, 40, connected ? ink : "off") + center(925, y + 31, b, "minor strong") +
      box(508, y + 5, 226, 40, `frame ${ink}`) + center(621, y + 31, f, "minor white") +
      (i === 4 ? "" : connected ? arrow(`M797 ${y + 25}H736`, ink) : arrow(`M444 ${y + 25}H506`, ink)))
  }).join("")}
  ${group("pack", title(34, 363, "One 4 KiB frame") + label(269, 361, "PAGE SCALE    /    physical extent ≠ valid ≠ message length", "caps") +
    panel(start, 397, byte(2128) - start, 46, "violet") + box(byte(2128), 397, byte(4096) - byte(2128), 46, "unused", 0) +
    box(start, 397, byte(160) - start, 46, "kernel", 0) +
    center(324, 426, "SignWire · valid = 2128", "label strong") + center(815, 426, "1968 B beyond valid", "label strong") +
    [0, 2128, 4096].map(n => center(byte(n), 388, `${n}`, "minor")).join("") +
    line(`M66 444V480 M${byte(160)} 444L1054 480`, "fan") +
    label(66, 498, "REQUEST   /   enlarged [0,160)    ·    00 3c 45 00 = status, handle length, 69 LE", "caps") +
    span(0, 4, 531, "ink", "") + span(4, 64, 531, "violet", "wrapped handle · 60") + span(64, 80, 531, "off", "zero") +
    span(80, 149, 531, "sea", "signed message · 69") + span(149, 160, 531, "off", "0 …") +
    [0, 4, 64, 80, 149, 160].map(n => center(detail(n), 524, `${n}`, "minor")).join("") +
    line(`M${detail(4)} 572v13H${detail(64)}v-13 M${detail(80)} 572v13H${detail(149)}v-13`, "bracket") +
    center(detail(34), 607, "nonce 12 / encrypted scalar 32 / tag 16", "minor") +
    center(detail(114), 607, "RP hash 32 / UP 1 / count 4 / hash 32", "minor") +
    center(560, 639, "Zero padding continues through byte 2127. Header and slot widths stay fixed.", "brief"))}
  ${group("dispatch", label(66, 686, "REPLY    /    field widths schematic    ·    00 00 n₀ n₁ = OK, no handle, n LE", "caps") +
    panel(66, 718, 115, 43, "ink") + center(123, 745, "header") + panel(181, 718, 379, 43, "off") +
    center(370, 745, "cleared handle slot · 76") + panel(560, 718, 267, 43, "sea") +
    center(694, 745, "DER · n bytes") + panel(827, 718, 227, 43, "off") + center(940, 745, "cleared tail") +
    [66, 181, 560, 827, 1054].map((x,i) => center(x, 711, ["0","4","80","80+n","2128"][i], "minor")).join("") +
    center(560, 792, "The client copies only [80,80+n), then scrubs [0,2128) and unmaps all 4096 bytes.", "brief"))}
  </svg>`
}
