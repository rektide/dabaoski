import { arrow, box, center, esc, label, line, mark, panel, process, text, title } from "./draw.ts"
import { connections, sheets, type Sheet } from "./wiring.ts"

// Coordinates are shared across the three FIDO plates. The two edges of the
// CTAP frame stay put as the neighbouring endpoints change.
function drawing(sheet: Sheet) {
  const routes = connections.filter(item => item.sheets.includes(sheet))
  const drawn = new Set<string>()
  const pick = (id: string, content: string) => {
    const item = routes.find(row => row.id === id)
    if (!item) throw Error(`${sheet}: no reading for ${id}`)
    drawn.add(id)
    // Leave a wider invisible hit area around the fine conductors.
    const paths = content.replace(/<path d="([^"]+)" class="arrow /g,
      '<path d="$1" class="hit"/><path d="$1" class="arrow ')
    return `<a data-pick="${id}" href="#${id}" aria-label="${esc(item.title)}"><title>${esc(item.title)}</title>${paths}</a>`
  }
  function number(id: string, x: number, y: number) {
    return mark(x, y, routes.find(row => row.id === id)!.number)
  }
  function finish(height: number, body: string) {
    for (const {id} of routes) if (!drawn.has(id)) throw Error(`${sheet}: ${id} not drawn`)
    return `<svg class="blueprint circuit" viewBox="0 0 1200 ${height}" role="group" aria-label="${esc(sheets[sheet][1])}. Inspect a service or connection.">${body}</svg>`
  }
  return { pick, number, finish }
}

const tag = (x: number, y: number, s: string, ink = "ink") => center(x,y,s,`tag ${ink}`)
const cap = (x: number, y: number, s: string) => text(x,y,s,"caps end")
const post = (d: string, ink = "sea") => arrow(d, ink, "post")
const reply = (d: string, ink = "sea") => arrow(d, ink, "back")
const queue = (x: number, y: number) => box(x,y,38,34,"queue") +
  line(`M${x+7} ${y+9}h24m-24 8h24m-24 8h24`,"queue-lines")

export function board(sheet: "wiring" | "opt3-pqc" | "4elf") {
  const {pick, number, finish} = drawing(sheet)
  const split = sheet !== "4elf"
  const pq = sheet === "opt3-pqc"
  const upper = split ? `
    ${pick("usb-n",
      process(14,14,253,149,"usb-bao1x","sea") + number("usb-n",242,38) +
      label(28,65,"OS · loop + USB IRQ","caps") +
      panel(27,80,226,68,"sea") + title(40,106,"FIDO") + title(139,106,"CDC serial") +
      label(40,132,"64 B") + label(139,132,"chunks") +
      line("M126 80V148","bracket sea") +
      arrow("M78 226V150","sea") + reply("M108 149V224") +
      tag(156,189,"wait ↑","sea") + tag(159,209,"report ↓","sea") +
      arrow("M45 226V150","sea") + tag(27,201,"TX","sea") +
      arrow("M350 98H255","sea") + reply("M253 136H348") + tag(303,88,"serial","sea") + tag(303,126,"RX","sea"))}
    ${pick("control",
      process(350,14,490,149,"dabao-ctl-svc","sea") + number("control",816,38) + cap(782,40,"◆ NONE") +
      panel(364,58,170,90,"sea") + title(377,83,"Serial RX") +
      label(377,108,"Postcard + COBS") + label(377,131,"decode → cmd") +
      post("M534 116H589") + tag(562,105,"post","sea") +
      panel(591,58,235,90,"sea") + title(605,83,"Main · control bus") +
      label(605,108,"settings · serial TX") + label(605,131,"counters · callbacks") +
      post("M529 226V165") + tag(590,198,"boot / fault","sea"))}
    ${pick("indicator",
      process(924,14,262,149,"dabao-indicator-svc","gold") + number("indicator",1161,38) +
      label(939,65,"◆ 4 · main → ◇ anim") + panel(938,79,234,69,"gold") +
      title(951,105,"Mirror to Control") + label(951,131,"no lamp selected") +
      post("M840 67H922","gold") + tag(882,57,"blink","gold") +
      post("M924 134H842","gold") + tag(882,123,"mirror","gold") +
      post("M1145 226V165","gold") + tag(1091,199,"UP / wink","gold"))}
    ${pick("tuning",
      post("M999 226V181H818V165","red") + tag(882,173,"sample","red") +
      post("M730 163V205H958V224","sea") + tag(779,195,"tuning","sea"))}
    ${pick("hid-observer",post("M246 226V187H392V165") + number("hid-observer",278,187) + tag(352,207,"keepalive Δ","sea"))}
    ${pick("hid",
      process(14,226,253,314,"baosk-hid-svc","sea") + number("hid",242,250) +
      panel(28,269,225,77,"sea") + title(41,295,"Main · ◆ 1") +
      label(41,318,"pending_recv") + label(41,338,"SendPacket → USB") +
      panel(28,445,225,80,"sea") + title(41,472,"USB RX thread") +
      label(41,496,"u2f_wait_incoming") + label(41,516,"packet | error") +
      post("M60 445V348") + tag(99,401,"8100","sea") +
      arrow("M193 445V415","sea") + queue(174,379) + arrow("M193 379V348","sea") +
      tag(147,365,"FIFO · 16","sea"))}
    ${pick("hid-pages",arrow("M364 289H255","sea") + tag(307,280,"RecvPacket","sea") +
      reply("M253 333H362") + tag(307,323,"reply","sea") +
      arrow("M364 476H291V361H221V348","sea") + number("hid-pages",291,413) +
      tag(327,466,"send","sea"))}` : `
    ${pick("direct",
      process(14,14,253,526,"usb-bao1x","sea") + number("direct",242,38) +
      label(28,65,"OS · direct FIDO HID","caps") +
      panel(28,87,225,84,"sea") + title(41,115,"USB IRQ") +
      label(41,138,"hid_packet · RX") + label(41,159,"fido_tx_queue · TX") +
      post("M65 171V268") + arrow("M213 269V173","sea") +
      tag(140,211,"IRQ bridge","sea") + tag(140,233,"768 ↓  ↑ SW","sea") +
      panel(28,269,225,77,"sea") + title(41,295,"USB loop") +
      label(41,318,"fido_listener") + label(41,338,"or fido_rx_queue") +
      arrow("M364 289H255","sea") + tag(307,280,"wait","sea") +
      reply("M253 333H362") + tag(307,323,"RxAck","sea") +
      arrow("M364 476H291V361H221V348","sea") + tag(327,466,"send","sea") +
      label(28,404,"One FIDO client PID","strong minor") + label(28,431,"CTAP · Arc<UsbHid>") +
      label(28,474,"RX → wait_incoming") + label(28,500,"TX → u2f_send"))}
    ${pick("boot-n",panel(350,14,490,149,"ink") + number("boot-n",377,41) + title(402,47,"CTAP main · before the fork") +
      label(368,80,"HAL → USB status → Store.Init") + label(368,108,"Presence → Crypto.init → event_sid") +
      label(368,136,"register listener → channel → threads") +
      arrow("M350 82H286V252H184V267","sea") + reply("M228 269V262H305V123H348") + arrow("M595 163V224"))}
    ${pick("packaging",box(924,14,262,149,"key") + title(939,42,"4elf · build defaults") +
      label(939,72,"C3 · full OpenSK") + label(939,97,"bare PB12 · 44 KiB") +
      label(939,128,"no delegated I/O"))}`

  return finish(864, `${upper}
    ${pick("mux-n",process(350,226,490,314,"baosk-ctap-svc","ink") + cap(824,253,"3 THREADS") +
      panel(364,269,175,77,"sea") + title(377,295,"RX thread") +
      label(377,318,split ? "HidReceiver" : "UsbHid") + label(377,338,split ? "4 KiB RX page" : "untimed wait") +
      arrow("M450 346V384H574","sea") + tag(509,375,"UsbPacket","sea") +
      arrow("M739 346V384H616","red") + tag(678,375,"Presence","red") +
      tag(595,359,"mpsc") + queue(576,367) + arrow("M595 401V418") +
      panel(364,420,462,105,"ink") + number("mux-n",387,443) + title(410,449,"OpenSK worker · BaoskEnv") +
      label(379,478,"MuxConsumer · packets + presence latch") +
      label(379,507,split ? "HidSender   Store   RemoteCrypto   UP" : "UsbHid      Store   RemoteCrypto   UP","minor strong"))}
    ${pick("pad",process(924,226,262,314,"baosk-presence-svc","red") + number("pad",1161,250))}
    ${pick("touch-return",panel(651,269,175,77,"red") + number("touch-return",673,290) + title(696,296,"Main") +
      label(664,318,"◇ event_sid") + label(664,338,"receive_message") +
      post("M938 289H828","red") + tag(883,279,"PREV","red") +
      arrow("M826 333H936","red") + tag(883,323,"4 + SID","red") +
      arrow("M826 475H861V358H954V348","red") + tag(880,458,"UP","red"))}
    ${pick("pad",
      panel(938,269,234,77,"red") + title(951,295,"Main · ◆ 1") +
      label(951,318,"state machine") + label(951,338,"listener_cid → CTAP") +
      post("M971 346V446","red") + post("M1137 448V348","red") +
      panel(938,448,234,77,"red") + title(951,474,"Monitor · ◇ cmd_sid") +
      label(951,497,"raw_status → filter") + label(951,517,"PREV → main") +
      (split ? "" : tag(1053,390,"cmd ↓","red") + tag(1053,414,"PREV ↑","red")))}
    ${split ? pick("tuning",panel(985,366,139,60,"sea") + number("tuning",1005,385) + title(1026,391,"Bridge") +
      label(994,415,"◇ tuning_sid") + post("M1055 426V446")) : ""}
    ${pick("pad",panel(924,590,262,122,"red") + title(939,618,"BIO core · PB12") +
      label(939,642,"drive low → time rise") +
      line("M940 666h31v-13h15v13h62q24 0 36 -13h81","wave red") +
      label(939,694,"FIFO 3 · cycle delta") + arrow("M972 590V527","red") + tag(1032,570,"SFR_RXF3","red"))}
    ${pick("store-n",process(350,590,228,122,"baosk-store-svc","gold") + number("store-n",554,613) +
      label(364,643,"◆ 1 · EncryptedPersist") + label(364,667,"Wasefire → keystore") + label(364,692,"44 KiB · stock") +
      arrow("M444 525V588","gold") + reply("M470 590V527","gold") + tag(521,570,"KV","gold") +
      arrow("M402 712V728H353V749","gold") + arrow("M503 712V749","gold"))}
    ${pick("vault-n",process(597,590,243,122,"baosk-crypto-svc","violet") + number("vault-n",816,613) +
      label(612,643,"◆ 1 · CryptoVault") + label(612,667,"Zkn AES · ComboHash") + label(612,692,"ES256 / ES384") +
      arrow("M630 525V588","violet") + reply("M656 590V527","violet") + tag(745,570,"RNG · CBC · sign","violet") +
      arrow("M678 712V740H411V749","violet") + arrow("M764 712V749","violet"))}
    ${pq ? pick("pqc",process(14,590,253,122,"baosk-pqc-svc","violet") + number("pqc",242,613) +
      label(28,643,"◆ 1 · ML-DSA-44 / 65") + label(28,667,"worker · 256 KiB stack") + label(28,692,"ready ⇢ Control") +
      arrow("M380 540V562H217V588","violet") + tag(121,567,"try_connect only","violet") +
      arrow("M248 712V749","violet")) :
      pick(sheet,box(14,590,253,122,"key") + number(sheet,39,614) + title(63,620,"Read the routes") +
      label(29,647,"◆ name   ◇ private") + label(29,670,"1 = name lookup cap") + label(29,693,"UP = user presence"))}
    ${pick("directory",process(14,751,196,58,"xous-names","ink") + number("directory",186,774) + label(27,796,"name → local CID"))}
    ${pick("os-n",process(224,751,222,58,"keystore","ink") + label(238,796,"oracle · RRAM I/O") +
      process(460,751,380,58,"bao1x-hal-service","ink") + number("os-n",816,774) +
      label(474,796,"TRNG · BIO setup · suspend/resume") +
      process(854,751,137,58,"xous-log","ink") + label(868,796,"init_wait") +
      process(1005,751,181,58,"xous-ticktimer","ink") + label(1019,796,"sleep · clock") +
      arrow("M800 751V727H952V714") +
      arrow("M1172 491H1195V730H1138V749") + tag(1097,736,"20 ms"))}
    ${pick("packaging",box(14,822,322,34,"kernel") + number("packaging",36,839) +
      text(59,845,`apps.uf2   /   ${sheet === "wiring" ? "opt3" : sheet}   ·   ${split ? pq ? 8 : 7 : 4} apps`,"node-title white"))}
    ${pick("os-n",box(350,822,836,34,"kernel") +
      label(370,844,"Xous kernel   /   CID → queue   /   sender → PID:TID   /   page maps   /   IRQ","minor white"))}
    ${pq ? pick(sheet,number(sheet,1161,839) + text(1136,844,"8 apps","caps white end")) : ""}`)
}

export function pivBoard() {
  const {pick, number, finish} = drawing("piv")
  return finish(708, `
    ${pick("piv",box(16,14,1168,70,"kernel") + number("piv",47,49) +
      text(76,45,"PIV  /  Choose one APDU entrance","node-title white") +
      label(76,68,"Separate workspace member · neither entrance is selected by the three FIDO presets","minor white"))}
    ${pick("apdu",process(16,116,334,150,"A  /  Xous IPC client","sea") + number("apdu",322,141) +
      label(32,174,"SendApdu · 4 KiB page") + label(32,201,"ResetSession · GetVersion") + label(32,236,"usb-ccid off","caps sea") +
      arrow("M350 174H412","sea") + reply("M414 227H352") + tag(382,163,"lend","sea") + tag(382,216,"reply","sea"))}
    ${pick("ccid",process(16,337,334,150,"B  /  USB service + CCID","sea") + number("ccid",322,362) +
      label(32,395,"ccid_wait_incoming") + label(32,422,"ccid_send · WTX") + label(32,456,"needs matching OS","caps sea") +
      arrow("M414 393H352","sea") + reply("M350 452H412") + tag(382,383,"wait","sea") + tag(382,442,"APDU","sea"))}
    ${pick("piv",process(414,116,397,371,"baosk-piv-svc · ◆ 1","ink") +
      panel(449,159,328,91,"sea") + title(466,189,"serve_ipc") + label(466,218,"◆ named SID receives") +
      panel(449,370,328,101,"sea") + title(466,402,"serve_ccid") + label(466,431,"SID registered, not served") +
      arrow("M609 250V277") + arrow("M609 370V343") +
      panel(449,279,328,62,"ink") + title(466,305,"PivApplet · ECC") + label(466,327,"APDU → dispatch → response"))}
    ${pick("piv-up",process(908,116,276,150,"baosk-presence-svc","red") + number("piv-up",1159,141) +
      label(924,173,"◆ 1 · if connected") + label(924,202,"begin → poll → end") + label(924,232,"PB12 · Pending if absent") +
      arrow("M777 294H843V173H906","red") + reply("M908 231H871V324H779","red") +
      tag(881,162,"poll","red") +
      box(908,337,276,150,"key") + title(924,367,"Optional posts") +
      label(924,401,"dabao-ctl-svc") + label(924,427,"dabao-indicator-svc") +
      label(924,459,"feature gated","caps") + post("M811 409H906"))}
    ${pick("piv-bank",arrow("M498 487V545","gold") + arrow("M730 487V545","violet") +
      process(16,547,588,145,"keystore · extended RRAM","gold") + number("piv-bank",573,571) +
      panel(32,599,269,74,"off") + label(46,626,"FIDO · optional 256 KiB") + label(46,652,"[1536,9728)") +
      panel(312,599,276,74,"gold") + title(326,626,"PIV · 256 KiB") + label(326,652,"[9728,17920)") +
      panel(622,547,562,145,"violet") + title(638,574,"Inside PIV · two HAL entropy clients") +
      label(640,606,"RramPivStore          SoftwarePivCrypto") + label(640,638,"store key             handle key") +
      label(640,665,"two checked TRNG clients · Zkn AES · soft SHA","caps violet"))}`)
}
