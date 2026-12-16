import type { Reading } from "./model.ts"

export const routes = {
  touch: ["Touch", "wake", "PB12 confirms while the worker waits. No Cancel arrives. The key signs and returns an assertion."],
  cancel: ["Cancel", "cancel", "The host cancels on the same channel before touch is confirmed. The key returns Canceled (0x2d), unsigned."],
  early: ["Both before poll", "early", "Confirmation and then Cancel are queued before the first poll of a new wait. The poll sees confirmation, skips USB and lets the key sign."],
  late: ["Both inside recv", "race", "The poll sees Pending. Confirmation and then Cancel reach the USB receive together. It takes the packet first: Canceled (0x2d), no signature."],
  expire: ["Deadline", "expire", "Neither confirmation nor Cancel arrives. Keepalives repeat until the 30 s deadline. The key returns Timeout (0x2f), unsigned."],
}
export type Route = keyof typeof routes
export const lanes = {
  I: "USB IRQ", U: "USB loop", R: "CTAP RX", W: "CTAP worker", L: "CTAP main",
  P: "Presence main", M: "Monitor", T: "Ticktimer", S: "Store", V: "Crypto", K: "Keystore", H: "HAL TRNG",
}
export type Lane = keyof typeof lanes
export type Step = Reading & {
  chapter: string, edge: string, via: string, routes: Route[], waits: string
}
export const steps: Step[] = []
let chapter = ""
let via = ""
let paths: Route[] = []
const all = Object.keys(routes) as Route[]
const signed: Route[] = ["touch", "early"]
function part(section: string, port: string, choices = all) {
  chapter = section
  via = port
  paths = choices
}
// Edge: source, operation, destination. ! blocking, : reply, > post,
// = folded call+return, . local, + channel. waits: +/- hatch transitions.
function step(id: string, edge: string, title: string, signal: string, body: string, state: string,
  refs: string, waits = "", links = "") {
  steps.push({ id, chapter, via, routes: paths, edge, title, signal, body, state, refs, waits, links })
}

part("A   /   Deliver the last request report", "reader")
step("receive", "R!U", "Leave a receive open", "129 · U2fRxDeferred · RxWait",
  "Assume an allocated MainHid channel c. The host is sending GetAssertion with one 241-byte non-resident ES256 ID, up=true, no UV, no extensions and a 32-byte client hash. Follow the last report; the earlier ones used the same path.",
  "RX lends a USB buffer with timeout_ms=None. With no data queued, the server takes the envelope into fido_listener. RX blocks. USB can still receive. CTAP main waits on event_sid.",
  "uc:173-188 ua:36-43 usb:325-364 usb:390-392 ct:570-589 ct:671-678", "+R +L")
step("irq-in", "I>U", "Stash bytes, post a scalar", "IrqFidoRx · 768 | 0 0 0 0",
  "The kernel redirects the claimed IRQ to composite_handler in usb-bao1x. RawFido::read_report yields 64 bytes. The handler stashes them in hid_packet, then try-sends a scalar to the driver’s own connection. No report bytes travel in that scalar.",
  "This is IRQ context, not the application RX thread. The handler ignores the send result; this schedule assumes delivery. The USB loop pops the staged report outside the interrupt.",
  "irq:11-40 hw:134-148 hw:349-362 ua:68-73 usb:419-422")
step("rxack", "U:R", "Release the held envelope", "RxAck · data[64]",
  "The USB loop takes fido_listener, replaces the wrapper’s data and code, then lets the envelope drop. The returned memory makes RX eligible to resume. If the report arrived first, USB would instead append to fido_rx_queue and satisfy the next RxWait from its front.",
  "hid_packet bridges IRQ to server. fido_rx_queue bridges server to a future reader. Neither is CTAP’s pending_usb. A loan can remain outstanding across many server iterations.",
  "usb:419-439 usb:348-364 envelope:128-144 syscall:497-538", "-R")
step("enqueue", "R+W", "Send to the local channel", "MuxEvent::UsbPacket([u8;64])",
  "RX copies the report out and sends a Rust enum through a cloned mpsc sender. A worker in recv_timeout can wake. It drains available messages, appends packets to pending_usb and takes the front.",
  "One address space; no Xous server ID is required for this Rust handoff. The channel targets the worker’s inbox, not a direct call into OpenSK.",
  "ct:360-379 ct:401-433 ct:574-589 uc:178-184", "", "inbox")
step("rearm", "R!U", "Post the next read", "RxWait · another loan",
  "In this schedule RX gets back into its loop before the worker parses the completed message. It leaves another envelope with USB. Nothing in the channel send requires that relative order.",
  "RX now waits independently. This is the receive that can bring in a Cancel report even while OpenSK is several stack frames deep in GetAssertion.",
  "ct:570-591 usb:348-392", "+R")
step("parse", "W.W", "Enter OpenSK synchronously", "c | 90 | len | 02 …  + continuations",
  "Each poll_hid_once passes one packet to MainHid. The initial packet has a four-byte channel, command and two-byte length, leaving 57 payload bytes. Continuations carry 59. When the message completes, Cbor goes through process_command → process_get_assertion.",
  "The worker stays inside this call through selection, waiting and signing. c is a CTAPHID channel on USB; it has no relationship to a process-local Xous CID.",
  "env:479-502 hid:392-414 main:55-68 main:96-106 cmd:62-66 ctap:805-818")

part("B   /   Find a credential before asking for touch", "storage")
step("policy", "W=S", "Check the UV policy", "Find(2038) → absent",
  "With no PIN authorization and no built-in UV request, OpenSK checks always-UV for up=true. Assume no forced policy and no stored ALWAYS_UV entry. It sets the UP flag for the intended assertion, then hashes the RP ID locally.",
  "The flag has been prepared; it is not yet signed. If always-UV applied, this request would stop here. Double arrows fold one or more complete blocking exchanges into a row.",
  "ctap:1337-1398 ctap:272-277 persist:439-445 keys:120-124 env:214-227 sc:101-121")
step("lookup", "W=S", "Try resident keys first", "4 · ListKeys → filter [1700,2000)",
  "Even with a supplied ID, find_credential walks the resident iterator first. StoreClient::iter returns logical indices from ListKeys; OpenSK calls Find only for indices in the credential range. Choose an empty resident set, so the scan misses without a record read.",
  "The ID is not a storage offset. ListKeys has a 1028-byte codec. Next comes Find with a different layout. OpenSK now tries unwrap_credential against the same allowed ID.",
  "ctap:1289-1318 cred:39-77 persist:109-125 keys:92-100 sc:150-163 sc:219-222 sa:39-50 sa:327-348")
step("find", "W!S", "Fetch the master record", "1 · Find(2046) · fe 07 00 00 00 00",
  "get_master_keys calls key_store_bytes. The helper expects a previously stored 128-byte value. The loan begins with the little-endian logical key, status, reserved byte and a little-endian length. WIRE_LEN is 6 + 1023 = 1029, despite the nearby 1028 comment.",
  "CTAP’s worker blocks. Store decodes the request in its mapping and calls EncryptedPersist::find. This is a value lookup, not the OS keystore’s chip-key operation.",
  "helper:175-185 helper:247-271 persist:639-644 keys:152-160 sa:39-44 sa:160-202 sc:101-118 sm:58-78", "+W")
step("slot", "S=K", "Read through another loan", "AppKeyOp · 32 B per slot",
  "Inside the outer loan, the Wasefire log calls its storage adapter. A byte range can span several slots. For each backend read, DabaoKeystoreBackend adds the reserved base and keystore::read_app_key lends its own request to the OS keystore.",
  "Store can itself block with CTAP still waiting on it. This row folds the slot reads; no physical log position, cache behavior or exact count is inferred. The CTAP page is not forwarded to keystore.",
  "kv:375-386 kv:227-238 kv:112-138 oracle:62-85 ks:392-402")
step("master", "S:W", "Return 128 plaintext bytes", "fe 07 00 00 80 00 | value[128]",
  "Store authenticates the logical key as associated data, decrypts the stored nonce + ciphertext + tag and re-encodes FindWire. The value occupies [6,134). CTAP copies it into its own memory. Success here means the prior master record was available.",
  "OpenSK splits four 32-byte fields: AES, authentication, credRandom without UV, credRandom with UV. The last two aren’t used here. The service’s at-rest key did not come back with them.",
  "sealed:236-278 sm:76-92 sa:190-201 sc:112-121 helper:247-271", "-W")
step("authenticate", "W.W", "Authenticate the outer ID", "1 version + 16 IV + 192 CBC + 32 MAC",
  "The helper verifies HMAC-SHA256 over bytes [0,209) against [209,241) before dispatching by version. The credential bytes are still encrypted. The nested wrapped signing handle has not been imported.",
  "The local protocol implementation can verify the MAC because it has the authentication key. The AES operation takes another path.",
  "helper:166-204 trait:44-147 vc:280-287")
part("B   /   Find a credential before asking for touch", "crypto")
step("cbc", "W=V", "Open the 192-byte body", "9 · Aes256CbcDecrypt · valid 2100",
  "CTAP supplies the AES key [4,36), IV [36,52) and ciphertext [52,244) of an Aes256CbcWire loan. One chunk suffices. Crypto decrypts in place; the transport copies back plaintext. This is not the signing loan.",
  "OpenSK removes padding, parses CBOR and compares the enclosed RP hash. Assume an eligible policy. The selected source still contains a wrapped private-key representation. No raw P-256 scalar has been requested.",
  "helper:189-207 helper:305-341 trait:270-285 vc:448-459 va:140-145 va:681-720 vault:983-999")

part("C   /   Open the check and let one slice pass", "monitor")
step("begin", "W!P", "Open a new check", "0 · BeginCheck | 0 0 0 0",
  "The chosen request has no valid token presence or built-in UV. check_user_presence → check_init drains the worker inbox, marks the check active, resets the latch and sends a blocking scalar to Presence. The opcode and all four arguments happen to be zero.",
  "The worker waits for a scalar reply. RX is waiting on USB. Main is waiting on event_sid. None of those waits asks the monitor for a sample directly.",
  "ctap:1429-1439 ctap:887-893 env:339-342 ct:381-386 ct:508-516 pc:46-52", "+W")
step("arm", "P>M", "Post the arm command", "1 · SetCheckActive | 1 0 0 0",
  "Presence main opens its own state machine and clears its latch. MonitorProxy posts a nonblocking scalar on cmd_cid. Its poll_input stub returns Pending. The private monitor can wake from receive_message(cmd_sid).",
  "A successful post can ready a receiver or queue a command. The send has no completion handshake; a failed try_send is logged. The receipt below does not depend on the monitor having executed.",
  "pm:63-74 pm:108-128 pm:206-211 pl:238-245 pm:321-335 pm:506-513")
step("receipt", "P:W", "Return zero to the worker", "return_scalar(msg.sender, 0)",
  "Presence replies to the saved sender of BeginCheck. CTAP discards the scalar result. Only after check_init returns does OpenSK start its 30-second timer. The outer loop checks that clock before each wait.",
  "This reply releases the worker, not the RX or callback threads. The monitor may already have armed or may run later. Zero is not a sensor reading.",
  "pm:506-513 pc:46-52 ctap:435-455 ctap:107-109 syscall:584-617", "-W", "kernel")
step("probe", "W.W", "Poll locally, then park", "Pending → recv_timeout(≤100 ms)",
  "wait_with_timeout polls presence before attempting USB. Here the inbox is empty. recv_usb drains again, finds no packet or outcome, subtracts elapsed time and waits on the channel for the remainder of this 100 ms slice.",
  "This is not PresenceOpcode::Poll. The same worker can be woken by either producer. Choose a quiet first slice with no touch yet; the sampling loop and USB reader proceed independently.",
  "env:343-365 ct:393-429 ct:514-516 ctap:398-405", "+W", "inbox")
step("sleep", "M!T", "Defer a timer reply", "SleepMs(20) · keep sender",
  "Once armed, the monitor drains commands before sleeping. Ticktimer saves the sender in a TimerRequest and schedules a response. The check stays open in Presence main. The BIO sensing program continues independently.",
  "The monitor is now waiting for a reply, not spinning. The worker waits on its own channel. Unlike BeginCheck, the deferred timer reply is what ends the requested wait.",
  "pm:27-34 pm:330-350 timer:141-184 bio:246-290", "+M", "peripheral")
step("alarm", "T:M", "Resume sampling", "timer IRQ → return_scalar",
  "The Bao1x timer IRQ returns a scalar to the stored sender. This makes the monitor ready without switching across processes from IRQ context. When scheduled, it drains commands again before reading hardware, so a delivered disarm can suppress the sample.",
  "Repeat sleep → wake → drain → tick while needed. The quiet slice folds those repetitions. Clock checks and scheduling mean neither exactly five ticks per slice nor fixed input latency follows.",
  "alarm:45-65 syscall:584-606 pm:340-365", "-M")
step("keepalive", "W=U", "Keep the request open", "c | bb 00 01 02 · UPNEEDED",
  "The channel wait times out. A second local poll still sees Pending. The adapter reports both a no-packet result and a presence timeout. OpenSK sends a keepalive on c, then treats this timeout as a reason to loop.",
  "We choose a successful keepalive send. A packet from another channel would get busy on that channel; a same-channel non-Cancel packet is discarded in the wait. Compare the next slice using the schedule selector.",
  "env:358-374 ctap:405-455 hid:441-453 ct:444-450", "-W", "early race")

part("D   /   Which test observes the events?", "inbox", ["touch", "cancel", "late"])
step("inside", "W.W", "Pass the first test", "poll_presence() = Pending",
  "At entry to the next slice neither producer has delivered a new event. The worker reaches recv_usb. With no packet and no resolution it can park again. From here, change which events are visible when it drains.",
  "Compare Both before poll: that schedule skips this row. The next presence poll can return before recv_usb ever gets to choose a packet.",
  "env:343-365 ct:393-426", "+W", "early race")
part("D   /   Which test observes the events?", "monitor", ["touch", "early", "late"])
step("sample", "M.M", "Qualify a fresh touch", "Δ ≥ 5 · streak 1 → 2 → 3",
  "Bare mode uses the initial raw reading to arm. If already high, release is required first. With a nonzero baseline, three consecutive qualifying samples latch confirmation. A low sample resets the streak. Assume successful calibration and a fresh touch.",
  "Each sample follows a timer wake. The input is PB12, not a board switch. This schedule elides repeated sleeps and makes no claim about actual noise or timing.",
  "ph:482-519 ph:538-578 filter:10-19 filter:64-101 filter:162-166", "", "peripheral")
step("notify", "M>P", "Post the hardware event", "50524556 · PREV | 1 0 0 0",
  "The monitor sends Confirmed to its own process’s registered service, not straight to CTAP. Main rejects Pending, inactive checks and duplicates. On the first valid outcome it latches and asks the proxy to post OnOutcome to the monitor.",
  "Both monitor-to-main and main-to-monitor are Xous messages despite the shared address space. Bare mode has no feedback LED. Assume delivery throughout the successful chain.",
  "pm:382-389 pm:478-492 pl:247-262 pm:134-136 pa:9-30")
step("callback", "P>L", "Send PREV again", "listener_cid → event_sid · arg1=1",
  "Presence main posts the same event format on the reverse connection acquired at boot. A waiting CTAP main thread can become ready; otherwise a message can queue. notify_listener logs a drop on ServerQueueFull.",
  "This send does not wait for CTAP to consume it. A latched physical result and a worker that knows the result are different states. No check sequence number travels here.",
  "pm:412-441 pm:478-494 pm:557-578 pa:53-84", "-L", "reverse")
step("listener", "L+W", "Feed the presence producer", "MuxEvent::Presence(Confirmed)",
  "CTAP main validates the event opcode and first argument, sends the outcome to mpsc and loops back to event_sid. A worker waiting on the channel can wake. The worker’s own latch changes only when it handles the event.",
  "A wake does not force the worker to run before RX. In the two mixed schedules, allow a matching Cancel into that same channel before the next drain.",
  "ct:671-695 ct:360-379", "-W +L", "early race")
part("D   /   Which test observes the events?", "reader", ["cancel", "early", "late"])
step("cancel-in", "I>U", "Another USB report arrives", "c | 91 00 00 · CANCEL",
  "The host sends a Cancel initialization packet on the active channel. The USB handler uses hid_packet and IrqFidoRx again. USB does not interpret the cancellation policy. The scheduled worker has not yet taken a report.",
  "c must match the endpoint and channel of the waiting operation. Here the older USB queue is empty and delivery succeeds. This is an alternative input, not a timer firing.",
  "hid:49-66 hid:596-606 hw:349-362 ctap:383-422")
step("cancel-rx", "U:R", "Complete the next RxWait", "RxAck · CANCEL in data[64]",
  "USB takes the envelope posted by RX and writes the report. The envelope drops; RX can run again. Presence is not involved in this return.",
  "The host has delivered data to the reader. It has not yet interrupted a Rust function or made OpenSK cancel the outstanding operation.",
  "usb:419-435 uc:173-188", "-R")
step("cancel-post", "R+W", "Queue the Cancel packet", "MuxEvent::UsbPacket(CANCEL)",
  "RX sends the raw packet to the worker inbox. In the mixed cases the touch message is also there. Neither sender decides the outcome. Allow RX to reissue RxWait independently.",
  "The distinction is where the worker next tests the inbox, not a universal priority assigned to USB or to touch.",
  "ct:574-590 ct:360-379", "-W", "early race")
part("D   /   Which test observes the events?", "inbox", ["touch"])
step("wake", "W.W", "A timeout means success", "Ok(()) + RecvStatus::Timeout",
  "The worker processes Confirmed and finds no queued packet. recv_usb returns Timeout immediately because the active latch is resolved. The adapter polls again and returns successful presence with no packet. OpenSK exits the loop.",
  "The no-packet sentinel is different from a pending slice and from the human deadline. A touch already visible on entry could also have returned this pair via the initial poll.",
  "ct:401-411 env:343-374 ctap:399-429", "", "early race")
part("D   /   Which test observes the events?", "inbox", ["early"])
step("early", "W.W", "Both before the first poll", "Confirmed + [CANCEL] → success",
  "After the keepalive, let both messages accumulate before the next wait_with_timeout starts. poll_presence drains them, latches Confirmed and stages the packet. The adapter returns (Ok, Timeout) right here. recv_usb was never called in this slice.",
  "pending_usb still contains Cancel. EndCheck clears presence, not that deque. A later ordinary HID poll can encounter the packet outside the wait, where the Cancel arm returns None. Compare the same two inputs inside recv_usb.",
  "env:343-358 ct:360-396 ctap:402-429 hid:331-336", "", "race wake")
part("D   /   Which test observes the events?", "inbox", ["late"])
step("race", "W.W", "Both inside the USB receive", "Confirmed + [CANCEL] → packet",
  "The first poll already saw Pending. Now let both events reach recv_usb before its next choice. It drains, pops the front packet before testing the latch and returns Packet. The post-poll sees Confirmed. The pair is (Ok, Received).",
  "OpenSK examines Received before returning up_status. A matching Cancel wins at this particular test. Moving both arrivals earlier changes the result without changing their relative order.",
  "ct:401-423 env:358-374 ctap:398-429", "", "early cancel")
part("D   /   Which test observes the events?", "inbox", ["cancel", "late"])
step("cancel", "W.W", "Abort the original request", "Canceled → KEEPALIVE_CANCEL · 2d",
  "wait_and_respond_busy sees a Cancel initialization packet on the matching endpoint and channel. It exits with Canceled before sending another keepalive or returning the sampled UP status. Cancel itself gets no reply.",
  "check_user_presence still calls check_complete. The error belongs to GetAssertion. The host fixture checks this mechanism with MakeCredential and a never-confirming provider, not this mixed schedule.",
  "ctap:383-429 ctap:441-455 status:92-98 env:1278-1340", "", "early race")
part("D   /   Which test observes the events?", "inbox", ["expire"])
step("expire", "W.W", "Reach the outer deadline", "USER_ACTION_TIMEOUT · 2f",
  "Repeat pending waits and successful keepalives without a delivered outcome or matching Cancel. The outer timer is tested at the loop head. When it has elapsed, the default timeout error stands and check_complete still runs.",
  "This is not an exact 30,000 ms interrupt. A wait already in progress can finish. The deadline path also explains how a dropped PREV could leave the worker waiting after a physical confirmation.",
  "ctap:107-109 ctap:435-455 status:52-57 pm:420-426", "", "wake callback")

part("E   /   Close the check on every exit", "monitor")
step("end", "W!P", "Close the remote check first", "2 · EndCheck | 0 0 0 0",
  "check_complete runs on the way out of the wait, including cancellation. The event provider calls the remote client before clearing the local state. The server clears its active bit and latch and posts SetCheckActive(false).",
  "The disarm can queue while the monitor sleeps. The monitor drains again after sleeping. The server can reply without awaiting the monitor.",
  "env:376-379 ct:518-521 pc:67-73 pm:527-535 pl:290-295", "+W")
step("closed", "P:W", "Clear the worker latch", "Scalar1(0) → inactive → drain",
  "After the blocking call returns, MuxConsumer::end_check sets inactive, resets to Pending, then drains. Presence arriving while inactive is ignored. Packets are still queued. There is no signing call along the error exits.",
  "This separates remote state, monitor state and local state. The event format has no epoch. This reading assumes one fresh check and does not prove arbitrary interleavings safe or delivery guaranteed.",
  "pm:527-535 ct:360-396 ct:518-521 ctap:1429-1446", "-W")

part("F   /   Advance the counter, import, sign", "crypto", signed)
step("random", "W!V", "Choose the counter increment", "10 · GetRandom(4)",
  "On successful presence, OpenSK clears token flags. With the signature counter enabled, next_u32 requests four bytes via RemoteEntropy. Crypto receives a GetRandom loan. Assume the checked staging block needs a refill to show the nested dependency.",
  "The RNG call is for the counter. Signing below uses deterministic RFC 6979. This call does not generate a new credential.",
  "ctap:1431-1444 ctap:686-692 policy:240-242 rng:36-43 vc:255-273 va:140-145 vault:1000-1009", "+W")
step("refill", "V=H", "Refill only when needed", "4 × GetTrng(2) → 4 × Scalar2",
  "A CheckedEntropy refill draws a 32-byte block. OsTrngClient gets two u32s per blocking scalar from HAL’s TRNG server. It packs them little-endian. The checked layer rejects constant zero, all ones or an immediate repeat before serving bytes.",
  "This nested path is conditional. A staged remainder can satisfy a short call without a HAL round trip. The manager is a thread in HAL, not a new firmware process.",
  "health:145-182 health:194-203 trng:69-98 noise:91-126", "", "services")
step("increment", "V:W", "Return four random bytes", "Δ = u32 % 8 + 1",
  "The worker reads the four bytes as little-endian and computes an increment in [1,8]. The loan is finished. The store has not yet been modified.",
  "It is a global wrapping counter, not a per-account login count. Its read, update and re-read are separate IPC operations.",
  "rng:39-43 ctap:686-692 persist:137-153", "-W")
part("F   /   Advance the counter, import, sign", "storage", signed)
step("counter", "W=S", "Read, update, read again", "2047 · Find → Insert → Find",
  "The default Persist method reads GLOBAL_SIGNATURE_COUNTER (initial value 1 if absent), adds Δ with wrapping arithmetic and stores four native-endian bytes. generate_auth_data reads it back. Store encrypts inserted values under its own key.",
  "Three blocking calls are folded here. The counter update precedes signing. The protocol serializes the new count big-endian, even though the stored representation uses native order.",
  "persist:137-153 keys:155-161 ctap:1601-1619 sc:101-137 sealed:278-308")
step("compose", "W.W", "Build authenticator data", "rpIdHash[32] | 01 | count[4]",
  "For this request there is UP, no UV and no extension output. The worker now has 37 bytes of authenticator data. assertion_response will import the key before appending the 32-byte client-data hash to a copy for signing.",
  "The host supplied the hash. Neither a browser URL nor the whole clientDataJSON is passed to the vault. Counter bytes occupy [33,37) of authenticator data.",
  "ctap:1382-1398 ctap:1441-1465 ctap:1601-1619 ctap:1215-1224 ctap:1248-1251", "", "pack")
part("F   /   Advance the counter, import, sign", "crypto", signed)
step("import", "W=V", "Import is a public-key RPC", "2 · Ecdsa256PublicKey · valid 128",
  "PrivateKey::from_cbor dispatches ES256 import. The adapter sends the 60-byte handle in KeyGen256Wire, a different page loan. Crypto authenticates and unwraps it and derives public coordinates. The client retains handle, x and y.",
  "The reply has x in [64,96), y in [96,128). This is not the signature. These coordinates do not replace the public key registered by the relying party.",
  "pk:124-157 trait:434-445 vc:313-324 va:123-129 va:344-355 vault:338-350")
step("sign", "W!V", "Lend the signing page", "1 · SignEcdsa256 · valid 2128",
  "OpenSK appends clientDataHash. The transport sends the same handle again, now with 69 message bytes. A fresh mapped page moves into Crypto’s address space for the duration of this call.",
  "Open Page loan for the PTE transitions and the byte-level rewrite. The worker blocks; the rest of CTAP is still available to receive events.",
  "ctap:1248-1251 pk:84-98 trait:425-428 vc:301-311 va:123-129", "+W", "loan lend")
step("vault-work", "V.V", "Unwrap again and sign", "SHA-256 → RFC 6979 → DER",
  "The vault checks the request, unwraps the ES256 scalar under the algorithm-bound wrapping, hashes the message and signs the digest. The selected hasher uses ComboHash. The P-256 signing code runs in Crypto, not in the USB driver or a separate signing daemon.",
  "The signature replaces the request data in the borrowed frame. The page does not contain the unwrapped private number. The vault is relying on CTAP to have enforced policy.",
  "vault:262-318 vault:355-377 vault:827-844 vm:73-90", "", "dispatch")
step("returned", "V:W", "Take the signature out", "MemoryReturned → DER[n]",
  "The service’s borrowed message falls out of scope. Xous restores the sender mapping; the client validates the in-band reply and copies the DER bytes. A successful memory return alone says nothing about CryptoStatus.",
  "The signature vector is now usable by OpenSK in CTAP. The loan has ended before the USB transmission starts.",
  "envelope:128-144 syscall:492-538 vc:301-311 va:666-679", "-W", "restore cleanup")
part("G   /   Return to the original HID channel", "reader", signed)
step("encode", "W.W", "Frame the assertion", "00 | CBOR {descriptor, authData, sig}",
  "This non-resident source has no user handle and no extra candidates. OpenSK returns the credential descriptor with the original ID, authenticator data and signature. process_command prefixes status 00. MainHid segments the response on c.",
  "poll_hid_once collects reports and sends them one by one. It does not apply the GetInfo rewrite to this command. Only the steady-state outer poll resumes after the response.",
  "ctap:325-342 ctap:1252-1286 ctap:737-749 main:61-68 env:490-504")
part("G   /   Return to the original HID channel", "reader", ["cancel", "late", "expire"])
step("error", "W.W", "Frame one error byte", "c | 90 00 01 | 2d or 2f",
  "process_command puts the error code in a one-byte vector. MainHid returns it as the original CBOR transaction on c: Cancel gives 2d; the elapsed deadline gives 2f. The status is at offset seven of the first report.",
  "There is no second response for Cancel. These error exits skip the entire counter update, key import and signature path.",
  "ctap:735-749 main:96-106 status:52-57 hid:392-414 env:1308-1340")
part("G   /   Return to the original HID channel", "reader")
step("transmit", "W!U", "Lend one outbound report", "128 · U2fTx · Tx + data[64]",
  "EventUsbTransport sends from the worker, not via the reader. UsbHid::u2f_send copies one report into a new USB wrapper and lends it. The driver checks configuration and the bound PID, appends to fido_tx_queue and raises a software interrupt.",
  "This TX loan can coexist with another RX wait. The common handle is an Arc, but each call has its own buffer and its own waiting sender.",
  "ct:438-450 uc:210-221 ua:36-42 usb:441-462", "+W")
step("tx-irq", "U>I", "Drain TX in IRQ context", "sw_irq(FidoTx) → write_report",
  "The server yields while it waits for irq_serviced. The software IRQ branch removes queued reports and attempts RawFido writes, then sets that flag. The server clears it and replaces the wrapper code with TxAck on this path.",
  "write_report’s result is discarded here. TxAck describes the driver handshake. It cannot establish host receipt or remote signature verification.",
  "usb:458-477 hw:402-413")
step("txack", "U:W", "Return to the poll loop", "TxAck · repeat per report",
  "Each envelope return releases the sending worker. Repeat TX for any remaining reports, then check the wink edge and return to poll_hid_once. Main and RX remain independent producers. A later request starts with the same wiring.",
  "End of the modeled device path. No host acceptance, elapsed times or captured interleaving are asserted. Try the two mixed schedules with identical inputs.",
  "uc:210-221 env:490-504 ct:648-668", "-W", "early race legacy")
