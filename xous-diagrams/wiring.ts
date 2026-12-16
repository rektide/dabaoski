import type { Reading } from "./model.ts"

// A sheet is a selection of routes, not a union of all Cargo features.
export const sheets = {
  wiring: ["7 · opt3", "Seven apps · delegated I/O"],
  "opt3-pqc": ["8 · opt3-pqc", "Eight apps · separate PQC vault"],
  "4elf": ["4 · default", "Four apps · direct USB"],
  piv: ["PIV · separate", "PIV · outside the presets"],
  legacy: ["L · earlier", "Four apps · execution companion"],
}
export type Sheet = keyof typeof sheets
export type Connection = Reading & { sheets: Sheet[], number: number }
export const connections: Connection[] = []
const split: Sheet[] = ["wiring", "opt3-pqc"]
const fido: Sheet[] = [...split, "4elf"]
const card: Sheet[] = ["piv"]
function route(sheets: Sheet[], number: number, id: string, title: string, signal: string,
  body: string, state: string, refs: string, links: string) {
  connections.push({ sheets, number, id, title, signal, body, state, refs, links })
}
const packages = "build:74-110 build:148-159 pack:201-242"
route(["wiring"], 1, "wiring", "Two paths through one USB device", "opt3 · 7 app ELFs + 6 base services",
  "Follow a 64-byte report down the left side. HID talks to the USB driver; CTAP runs OpenSK. Follow a touch up the right side. Presence wakes CTAP directly, even though it also reports the result to Indicator.",
  "Across the top, Control handles serial commands and telemetry. Select a line or number to inspect it. Switch to 4elf for the build default, or add the eighth process with opt3-pqc.",
  `${packages} cf:52-64 cmain:760-785 delegate:177-207`, "hid touch-return control packaging")
route(["opt3-pqc"], 1, "opt3-pqc", "A separate vault joins the seven", "opt3-pqc · 8 app ELFs + 6 base services",
  "Look below HID. The extra process serves ML-DSA requests on its own stack. CTAP tries to connect at startup. That line stops at discovery: the OpenSK worker still receives the classical Crypto client.",
  "The service has its own page format and sends a ready event to Control. Selecting this image does not establish ML-DSA sign-in support.",
  `${packages} cmain:239-258 cmain:282-285 cmain:818-831`, "pqc vault-n wiring")
route(["4elf"], 1, "4elf", "CTAP talks straight to USB", "4elf · build & package default · 4 apps",
  "The RX thread blocks in the USB driver and the OpenSK worker sends through the same UsbHid. No HID process, Control bus, Indicator or tuning bridge sits between these four apps.",
  "This is today’s four-app source path. The earlier four-app drawing beside Execution uses a different OpenSK revision and different Store and Crypto messages.",
  `${packages} cf:40-61 cmain:637-685 cmain:703-732`, "direct packaging wiring legacy")
route(fido, 2, "packaging", "Which processes are in the image?", "--topology ≠ --profile",
  "The scripts select application executables by name: 4elf, opt3 or opt3-pqc. C0, C2 and C3 change the standard library and panic strategy, not this list. The build defaults to C3 and 4elf. Packaging can instead take an explicit service list.",
  "The build disables Cargo defaults, including CTAP’s bring-up responder. It supplies board features for full OpenSK. Package order follows image alignment, not startup order. The three baosk-xous-* libraries add no processes. PIV has no preset.",
  `${packages} build:19-27 build:165-191 pack:254-285 workspace:1-16 workspace:35-48 cf:40-64`, "4elf wiring opt3-pqc piv")
route(split, 3, "usb-n", "One controller, two clients", "usb-bao1x · FIDO HID | CDC serial",
  "The Xous base image owns the USB controller. Its FIDO path remembers the first sender PID. The HID process shares one UsbHid between its RX thread and main loop. Control uses the serial methods of the same OS service.",
  "Follow the two independent waits: HID waits for an incoming report; Control’s serial reader waits for binary chunks. CTAP calls neither USB method in the delegated path.",
  "usb:335-364 usb:441-455 uc:239-249 uc:282-305 hm:183-198 bus:498-517 cmain:186-197", "hid control direct")
route(split, 4, "hid", "Two reads can be waiting at once", "_baosk fido hid_ · ◆ 1",
  "USB can hold HID’s request for the next report. HID can independently hold CTAP’s RecvPacket envelope in pending_recv. Neither wait stops the HID server loop from accepting a SendPacket from CTAP’s worker.",
  "The USB reader queues a packet or error, dropping the oldest at 16, then posts 0x8100 to its own server. Main pairs a waiting envelope with the next item. Dropping that envelope returns CTAP’s RX page.",
  "ha:26-44 hm:74-104 hm:121-129 hm:183-219 hm:226-259 usb:380-395", "hid-pages mux-n hid-observer")
route(split, 5, "hid-pages", "One connection, two pages", "RecvPacket 2 ↓   SendPacket 1 ↑",
  "HidClient splits one CID into two handles. Each owns a reusable 4 KiB page. On receive, CTAP lends a page to HID and waits for the reply. On transmit the worker lends the other page, so a parked receive need not finish first.",
  "The wire frame is 65 bytes: a status byte and space for a 64-byte report. The USB driver uses its own buffer. Neither page is the signing page drawn in the earlier model.",
  "ha:26-44 ha:105-123 ha:139-160 hc:33-67 hc:78-118 hm:226-259 cmain:768-785 cmain:798-812", "hid mux-n")
route(["4elf"], 3, "direct", "The reader and sender share a PID", "Arc<UsbHid> · direct-usb",
  "CTAP checks USB configuration before opening Store. It goes ahead after a 500 ms budget even if USB is not configured. Main registers the presence listener, shares the USB handle and spawns RX and the worker.",
  "RX calls u2f_wait_incoming without a timeout. USB can retain the envelope. The worker calls u2f_send independently. In opt3 those two USB calls move into HID.",
  "cmain:59-84 cmain:189-197 cmain:504-522 cmain:637-688 usb:335-364 usb:441-455", "mux-n hid")
route(["4elf"], 4, "boot-n", "Open the clients before the fork", "HAL → USB → Store → Presence → Crypto",
  "At startup CTAP enables preemption and reads the reset reason through HAL. It opens the USB device, asks Store to initialize and connects to Presence and Crypto. The Crypto client caches a connection for calls made outside the environment.",
  "Only after these lookups does the full branch make a private presence server, the channel and the two additional threads.",
  "cmain:160-197 cmain:216-240 classicallib:51-86 cmain:637-685", "directory mux-n")
route(fido, 6, "mux-n", "One worker, two producers", "CTAP · no registered service name",
  "A packet or transport error comes from RX. A touch outcome comes from main, which listens on event_sid. Both producers send Rust values down one in-process channel. Only the OpenSK worker owns the receiver.",
  "The transport and presence adapters share MuxConsumer. It queues packets and latches a presence outcome during an active check. OpenSK is a library inside this worker, not another Xous service.",
  "cmain:386-449 cmain:637-685 cmain:768-806 cmain:818-836 cmain:861-882 root:46-51 lock:1787-1789 google:54-76", "touch-return store-n vault-n")
route(fido, 7, "touch-return", "Presence calls back into CTAP", "RegisterListener 4 → ◇ event_sid",
  "CTAP sends its private server ID as four scalar words to the named Presence server. Presence connects back and keeps a local connection ID. The registration reply and the later PREV message are separate.",
  "For an eligible result, Presence posts PREV to that private endpoint. CTAP main forwards the outcome to the worker. The worker sends BeginCheck and EndCheck to Presence but polls its local inbox. Control and Indicator are outside this return path.",
  "presenceapi:9-35 cmain:590-608 cmain:645-653 cmain:768-775 presence:613-640 presence:463-479 presence:527-549 cmain:861-882", "pad mux-n directory")
route(fido, 8, "pad", "From a pad to an outcome", "_baosk user presence_ · ◆ 1",
  "Board selection means bare PB12 here. A BIO core measures rise time and writes a cycle count to FIFO 3. The Presence monitor reads raw status and runs a filter. Its active loop sleeps in 20 ms steps; that is not the BIO waveform period.",
  "Main posts commands to the monitor’s anonymous cmd_sid. The monitor posts events back to the main server. Main applies the presence state machine before sending a result to CTAP.",
  "pf:33-43 bare:489-537 bare:572-611 bio:246-290 presence:29-42 presence:362-399 presence:429-456 presence:501-548", "touch-return os-n")
route(split, 9, "control", "The serial side of the device", "_dabao ctl bus_ · ◆ None",
  "Control’s reader waits for binary USB chunks, assembles Postcard + COBS frames and posts a local command scalar. Main owns the runtime settings and serial output. It can return status, request samples and send blink or wink commands.",
  "These presets select tuning, serial RX and the reboot branch, which looks up the suspend/resume manager in HAL. Bus clients try to send without waiting for a reply. A post does not guarantee delivery.",
  "build:96-109 busapi:13-35 bus:93-121 bus:375-438 bus:498-549 codec:1-28 buslib:35-74 hal:137-146 susres:30-40", "tuning indicator hid-observer")
route(split, 10, "tuning", "A second callback, a different job", "◇ tuning_sid → ◇ cmd_sid",
  "Presence gives Control a separate listener SID. A bridge thread accepts SetTuningStream and SampleCapNow and posts those commands to the monitor. This is not CTAP’s event_sid.",
  "The monitor sends samples straight to Control. Streaming uses five 20 ms ticks when active or five 50 ms slices when idle. A forced reading takes a separate reply path. A sensor reading is not the PREV outcome.",
  "pf:127-136 delegate:145-180 delegate:265-310 presence:35-43 presence:243-262 presence:310-339 presence:411-425 bus:153-198 bus:230-275 busapi:96-104", "pad touch-return control")
route(split, 11, "indicator", "Feedback without a selected lamp", "_dabao indicator_ · ◆ 4",
  "Presence posts prompts, outcomes and wink changes. Indicator forwards commands to a private animation worker and mirrors events to Control. For blink settings and wink bursts it registers its main SID with Control, not the worker’s SID.",
  "The two opt3 presets select indicator-ctl-mirror. They do not select WS2812, GPIO or Scroll Lock. The animation state can change without driving any of those outputs.",
  "ia:9-41 delegate:183-207 mirror:351-379 mirror:390-425 mirror:437-491 build:96-109 leds:43-76", "control touch-return")
route(split, 12, "hid-observer", "Which signals reach serial?", "HID → Control · EmitCtapKeepalive",
  "After a successful USB send, HID checks for a keepalive. It counts valid packets locally and posts when the channel or status changes. CTAP separately reports startup and can report a Store initialization error.",
  "Control counts and logs the keepalive, CTAP-op and custom scalars. Those cases don’t encode a serial frame. Compare the sample and Indicator paths, which do produce serial events.",
  "hm:152-179 hm:226-244 cmain:218-224 cmain:243-258 bus:201-228 bus:245-269 bus:278-307", "hid control tuning")
route(fido, 13, "store-n", "A logical key is not a slot", "_baosk rram kv store_ · ◆ 1",
  "StoreClient sends Init as a blocking scalar. Find and Insert lend serialized request buffers. The Store server wraps the Wasefire log in EncryptedPersist. It derives its wrapping key through keystore and obtains randomness via HAL.",
  "The backend translates a local index into a 32-byte application slot. Stock uses [128,1536), 44 KiB. The separate --keysize option selects [1536,9728), 256 KiB, and needs an extended OS layout. Neither number is the app image size.",
  "storeapi:17-22 storelib:38-87 storeipc:29-57 store:341-384 kslib:49-89 slots:51-83 build:117-123 fixedstore:94-132", "vault-n os-n")
route(fido, 14, "vault-n", "Where the signature is made", "_baosk crypto vault_ · ◆ 1",
  "CTAP keeps local SHA-256 for protocol work. Its Crypto client lends a serialized SignRequest containing a handle and message. The classical vault uses Zkn AES, ComboHash SHA-2, a keystore-derived wrapping key and checked hardware entropy.",
  "Snapshot D uses rkyv request and response types. Public base N still uses SignWire. The byte drawing under Page loan belongs to the earlier execution L.",
  "vaultapi:13-18 classicallib:281-311 classicalipc:91-103 classical:483-501 classical:511-552 fixedvault:282-311", "store-n os-n legacy")
route(["opt3-pqc"], 15, "pqc", "A lookup, not a signing call", "_baosk pqc vault_ · ◆ 1",
  "Main registers a server and starts a worker with a 256 KiB stack. Its ML-DSA-44 and -65 API uses a reusable 4 KiB page. The worker gets its own wrapping key and entropy and can post a ready scalar to Control.",
  "CTAP tries one nonblocking lookup and keeps the optional client in _pqc. It does not pass that client to run_opensk_service_delegated. The arrow here means startup discovery, not a request from GetAssertion.",
  "pqapi:156-163 pqmain:22-48 pqmain:55-76 pqmain:87-103 pqlib:26-37 pqlib:52-76 pqlib:120-131 cmain:243-258 cmain:282-285", "vault-n hid-observer")
route(fido, 16, "directory", "Read the diamonds", "◆ XousNames · ◇ anonymous SID",
  "A directory lookup gives the caller a local connection ID. Later sends use the kernel directly. The number beside a filled diamond is the registration limit, not a PID, thread count or proof of caller identity. None means no named connection cap.",
  "CTAP publishes no name. Its anonymous SID travels in a message. The same distinction applies to a monitor’s command server: both ends can live inside one process.",
  "names:172-199 names:288-316 kernel:1981-2039 presence:445-456 cmain:768-775 store:341-346 classical:516-521 presence:501-506", "touch-return os-n")
route(fido, 17, "os-n", "Six processes under the apps", "xtask dabao · X ce9a96e1",
  "usb-bao1x, xous-names, xous-log, xous-ticktimer, keystore and bao1x-hal-service are base services. HAL hosts the BIO, TRNG and suspend/resume servers. CTAP also uses HAL for preemption and reset state.",
  "A heavy outline marks a process, not a kernel component. The drawing omits repeated log, lookup and timer traffic. The kernel routes messages, remembers blocked senders and maps pages; arrow length has no timing meaning.",
  "dabao:1007-1045 hal:137-146 hal:657-669 noise:91-126 cmain:160-181 syscall:331-358 mmu:897-938", "directory packaging")
route(card, 1, "piv", "PIV is a separate applet", "baosk-piv-svc · no topology preset",
  "This workspace member handles smartcard APDUs, not CTAPHID reports. None of the three named image lists includes it. Read this sheet as an isolated source study, not a ninth process in the eight-app image.",
  "The two entrances are alternatives. Main registers the name in either mode, but only the IPC branch services that SID. The CCID branch needs matching USB support. Board storage also assumes the extended keystore layout.",
  `workspace:1-16 ${packages} applet:376-395 applet:438-446`, "apdu ccid piv-bank wiring")
route(card, 2, "apdu", "An applet behind a named server", "_baosk piv applet_ · ◆ 1",
  "With usb-ccid off, a Xous client lends a page for SendApdu. The frame reserves eight bytes, leaving up to 4,088 for the APDU. GetVersion and ResetSession use scalars.",
  "The server dispatches the command to PivApplet and encodes a response into the borrowed buffer. CTAP is not the caller in this drawing.",
  "pivapi:13-30 applet:288-337 applet:381-386 applet:438-446", "ccid piv-up")
route(card, 3, "ccid", "An alternative USB loop", "usb-ccid · requires a matching USB service",
  "With the feature on, main enters serve_ccid instead of serving the named IPC endpoint. The applet receives APDUs through ccid_wait_incoming and sends a response through ccid_send.",
  "Its touch-wait clock can request a waiting time extension. The firmware manifest calls for extra CCID RPCs; the stock Xous pin alone is not evidence of that pairing.",
  "pivfeatures:60-74 applet:238-249 applet:339-368 applet:438-446 workspace:58-63", "apdu piv-up")
route(card, 4, "piv-up", "A different presence client", "begin_check → poll_presence → end_check",
  "The applet tries to acquire Presence. Without a client its poll returns Pending. The adapter polls rather than installing CTAP’s event listener. Optional features add Control and Indicator notifications.",
  "Presence registers with a one-connection name limit. This drawing does not assume that PIV and CTAP can both obtain that client.",
  "applet:155-214 presence:501-506 pivfeatures:69-74", "piv-bank piv")
route(card, 5, "piv-bank", "The other extended bank", "RRAM [9728,17920) · 256 KiB",
  "The board branch builds its own encrypted store and ECC provider. It derives separate store and handle keys and opens two checked entropy sources. It does not send these operations through the FIDO Store and Crypto processes.",
  "Its backend addresses the second extended bank. The first extended bank is the optional FIDO range. Both are outside the stock 1,536-slot layout.",
  "pivslots:16-27 slots:22-48 applet:114-149 applet:252-263 applet:395-413", "piv store-n")
