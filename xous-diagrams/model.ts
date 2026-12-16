// Each reading has one stable fragment. The same material feeds both the
// linked inspector and the standalone, searchable text edition.
export type Reading = {
  id: string, title: string, signal: string, body: string, state: string, refs: string, links: string
}

export const wires: Reading[] = []
export const loans: Reading[] = []
function add(list: Reading[]) {
  return (id: string, title: string, signal: string, body: string, state: string, refs: string, links: string) =>
    list.push({ id, title, signal, body, state, refs, links })
}
const wire = add(wires)
const loan = add(loans)

wire("legacy", "One worker, two ways in", "Earlier model L · full CTAP · RV32",
  "This is Dabaoski, a FIDO authenticator on Xous. On the left, USB can return a report to the RX thread. On the right, Presence can send a new message to CTAP’s main thread. Both threads feed the same Rust channel. Only the worker runs OpenSK.",
  "Heavy outlines enclose processes. Follow the numbered connections or open Execution to watch a GetAssertion cross them. The six base services are user processes too; the kernel sits below all ten.",
  "dabao:1007-1045 features:94-104 ct:549-594 ct:616-650 ct:671-695", "receive race lend wiring")
wire("ports", "A name buys a connection", "register_name(name, Some(1))",
  "The three directory entries are _baosk rram kv store_, _baosk user presence_ and _baosk crypto vault_. For a blocking lookup xous-names counts the connection, obtains the SID and calls connect_for_process for the requester. It returns a CID installed in that process. Ordinary traffic then goes through the kernel, not the name service.",
  "A SID names a server. A CID is a local index plus two; another process can use the same number for a different server. Some(1) limits admission by name; it doesn’t authenticate CTAP. The diagram uses labels, not invented numeric IDs.",
  "names:172-199 names:288-316 kernel:1981-2039 sm:323-328 pm:452-457 vm:142-147 sa:17-22 pa:5-9 va:13-17", "startup reverse")
wire("startup", "The fork comes late", "main → run_opensk_service",
  "CTAP starts logging, opens names and ticktimer, enables preemption via HAL and reads reset state. It polls USB status in 20 ms steps, proceeding even after the 500 ms budget. Then: Store → Init (log errors), Presence, Crypto. The last connection is cached in a process-wide OnceLock for traits without an Env argument.",
  "Even the default ctap-bringup branch connects to those peers. The full branch drawn here later calls Ctap::new in the worker. That calls Persist::init again via BaoskEnv → StoreClient. Unlike the first logged Init failure, a failed OpenSK initialization hits unwrap.",
  "ct:54-78 ct:154-180 ct:198-238 profile:37-52 vc:95-129 ct:623-646 opensk:66-77 ctap:668-675 ctap:204-209 env:230-232 sc:224-226", "ports reverse")
wire("reverse", "Who holds the return path?", "RegisterListener · 4 | s₀ s₁ s₂ s₃",
  "CTAP main creates event_sid, a server absent from the directory. It sends the four u32 words to the named Presence server in a blocking scalar. Presence reconstructs the SID, connects directly and retains listener_cid. Scalar1(0) releases main, which sets up the channel and threads.",
  "The anonymous server is in CTAP. The CID used to send to it belongs to Presence. Later PREV is a new send on this reverse connection; it is neither this receipt nor the BeginCheck reply.",
  "ct:562-594 pa:9-35 pa:83-103 pc:25-44 pm:549-579", "listener begin")
wire("reader", "An outstanding USB loan", "UsbHid · Arc shared by RX and worker",
  "RX asks usb-bao1x for one report with no timeout. The USB server can hold the envelope and keep receiving messages, or supply queued bytes immediately. Its FIDO path records the first RX or TX sender PID. Both CTAP threads share that PID; the worker sends directly.",
  "The reader waits in a Xous call; OpenSK waits on a different object. The project reports three 250 ms idle timeout probes returning in 0–1 ms on X6PKYD. This path uses the untimed method.",
  "ct:567-591 ct:438-454 uc:173-188 usb:335-364 usb:441-455 board:476-481", "receive irq-in transmit")
wire("inbox", "One inbox, two views", "Rc<RefCell<MuxConsumer>>",
  "Main owns a sender for Presence events. RX has its clone for packets and errors. The worker alone owns the receiver, pending_usb deque, active flag and latched outcome. Its USB and presence adapters borrow that same state. No sibling sees a pointer to the inbox.",
  "The first non-pending outcome while active sticks. USB items append in order. A presence poll drains both kinds, but consumes no packet. A USB receive drains both and pops a packet before checking the latch.",
  "ct:319-346 ct:360-434 ct:499-521 ct:601-632", "probe early race")
wire("monitor", "Two servers in Presence", "cmd_sid ↔ registered service SID",
  "Main creates a private command SID, connects to it and passes both SIDs to a native create_thread_1 monitor. That thread owns Captouch and connects back to the registered SID directly. This local connect does not go through the one-place name lookup.",
  "MonitorProxy sends SetCheckActive on cmd_cid. The monitor sends PREV on server_cid. Main latches the first eligible result, posts OnOutcome back to the monitor and forwards PREV on listener_cid. Three sends, three destinations.",
  "pm:97-136 pm:277-289 pm:395-410 pm:478-493 pl:238-262", "arm sample notify")
wire("peripheral", "A program under the pad", "PB12 → BIO[12] → FIFO 3",
  "Captouch asks for one available BIO core, FIFO 3 and a dynamic pin. A tiny program drives low, waits, switches to input and measures cycles to a rising edge. It writes the delta then drains its own FIFO entry to avoid blocking. The monitor reads SFR_RXF3, which can expose the retained value.",
  "This loop runs on the I/O core. The 20 ms timer governs the monitor’s observations, not the waveform. BarePresenceHardware calls raw_status and its own filter, not the library’s wait_touch loop. No pad IRQ delivers a confirmation.",
  "ph:455-490 ph:538-583 bio:32-41 bio:55-102 bio:246-290 bioc:12-21", "sample sleep")
wire("storage", "The store can itself block", "_baosk rram kv store_",
  "StoreClient lives in CTAP. The service loop runs EncryptedPersist over RramKvStore. Wasefire is a library in that process. A backend read translates a local slot to an application index and calls the OS keystore with a separate AppKeyOp loan. The 32-byte slot is not a logical OpenSK key.",
  "At boot the store derives a wrapping key and opens the log; an open failure can trigger formatting. The range is application slots [128,1536). Data here is distinct from detached program images and from IPC pages.",
  "sc:85-111 sm:335-366 kv:112-138 layout:12-64 oracle:53-86 ks:392-412", "lookup slot master")
wire("crypto", "Code on both sides", "_baosk crypto vault_",
  "CTAP does protocol SHA-256 and HMAC locally. Its crypto transport uses the cached CID for CBC, public-key import and signing. Crypto initializes ComboHash, derives its own wrapping key under baosk-crypto-v1, opens checked entropy and runs a receive loop. Zkn AES executes in the vault.",
  "The vault’s ES256 signing input is a handle and a message. It gets no independent proof of touch. CTAP holds protocol secrets, including the returned OpenSK master record. The generated signing scalar is unwrapped on the vault side.",
  "vc:276-324 vm:30-87 vm:137-178 sha:1-10 vault:338-377 trait:44-99", "cbc import sign")
wire("services", "Six base processes", "xtask dabao · LoaderRegion::Flash",
  "USB, names, log, ticktimer, keystore and bao1x-hal-service are the base set. Within HAL, BIO and the TRNG manager are servers, not additional application images. Store and Crypto each use keystore and HAL entropy; CTAP uses HAL at startup. Presence uses HAL for BIO setup, then reads a hardware register.",
  "The baosk-xous-* crates are linked adapters. The diagram collapses system internals and common name, logging and elapsed-time traffic. It does not assign PID numbers or infer start times from the package list.",
  "dabao:1022-1045 hal:657-669 noise:91-126 trng:62-89 oracle:25-43 ct:154-172", "ports random peripheral")
wire("kernel", "Ready is not running", "send → deliver now | queue",
  "A server is an endpoint with a queue and possible waiting receivers. On bare metal with a waiting runnable receiver, a blocking send can switch straight into its thread, remembering the sender. Without a receiver, a successful queue insertion parks a blocking caller. A nonblocking send need not transfer control.",
  "Replies recover a waiting PID and TID. The kernel can switch back or leave a result for later; an IRQ reply takes the latter route. Blocking one worker doesn’t freeze its other threads. The drawings show dependencies, not a scheduler capture.",
  "syscall:259-288 syscall:331-358 syscall:378-422 syscall:549-617 irq:11-40", "receipt wake lend")

loan("loan", "One frame, two addresses", "SignEcdsa256 · opcode 1",
  "Freeze the successful worker at sign_ecdsa256. CTAP has already imported the handle in an earlier call. Now it maps a new R/W page, writes the fixed SignWire record and lends it to Crypto. Read downward through the two page tables, then compare the two views of the bytes.",
  "A and B are symbolic virtual addresses. F is one physical frame, not two copied buffers. The mapping is temporary. The record, its live fields and the page all have different lengths.",
  "vc:43-79 vc:301-324 va:597-630 syscall:209-228", "sign pack")
loan("pack", "Three lengths in one send", "buf.len = 4096 · valid = 2128",
  "Buffer::new rounds up to 4096. The codec fills [0,2128): a four-byte header, 76-byte handle slot and 2048-byte data slot. For ES256, 60 handle bytes plus 16 zeroes occupy that slot. The actual message is 37 bytes of authenticator data and the 32-byte client hash.",
  "00 3c 45 00 means OK placeholder, 60, little-endian 69. In the message the counter is big-endian. The RPC opcode is in MemoryMessage.id, outside this byte array. offset is None.",
  "vc:48-79 va:216-224 va:597-631 ctap:1601-1619 ctap:1248-1251", "compose lend")
loan("lend", "Revoke A, map B", "MutableBorrow → lend_memory(…, true)",
  "The kernel uses buf.len(), carrying valid separately. The RISC-V path gets F from A’s PTE, checks valid and not already shared, clears VALID, sets S and flushes. It activates Crypto’s map, installs F at B with R/W because the loan is mutable and A was writable, then restores the source address space.",
  "The worker cannot continue past send_message. Other CTAP threads can run, but A is invalid for the whole process. Crypto’s mapping covers all 4096 bytes; valid is a convention, not a sub-page permission.",
  "message:32-55 message:149-159 syscall:209-228 mmu:897-948", "kernel dispatch")
loan("dispatch", "Rewrite the same frame", "serve_loop → dispatch_wire",
  "Crypto clamps valid to the mapping length and passes that slice to dispatch_wire. It checks the handle and message lengths, copies the handle, unwraps the scalar and signs the message digest. encode_reply writes status, zero handle length and little-endian n, wipes [4,80), puts DER at 80 and clears the rest through 2128.",
  "n is the returned length, not 69 and not a fixed ES256 constant. The shared codec accepts at most 112 signature bytes. Neither codec addresses the 1968 bytes above valid. A returned page can also carry an error status.",
  "vm:102-126 vault:827-844 vault:355-376 va:634-679", "vault-work restore")
loan("restore", "Drop is the reply", "Envelope::drop → ReturnMemory",
  "When the loop iteration ends, the borrowed envelope’s Drop calls return_memory_offset_valid. The kernel recovers the waiting sender and the original mapping. It clears B’s PTE, flushes, checks A’s shared bit, clears it, restores VALID and flushes again.",
  "MemoryReturned(offset, valid) and a ready client are kernel results. The caller might resume directly or later. This is not a second message containing DER; no explicit return_scalar is needed on this path.",
  "envelope:128-144 syscall:429-450 syscall:492-538 mmu:951-1001", "cleanup returned")
loan("cleanup", "Copy out, then unmap", "decode_reply → to_vec → Drop",
  "CTAP verifies status and the signature length, then copies [80,80+n) to a Vec. Dropping its Buffer does volatile writes over 0..used, a compiler fence, and unmaps the allocation. Here used is 2128, despite the comment describing a page scrub.",
  "The response Vec outlives the loan. The next transfer, a 64-byte HID report inside a USB IPC wrapper, is a separate allocation and a separate call. The W snapshot uses serialized SignRequest and SignResponse instead of this layout.",
  "vc:301-311 va:666-679 vc:82-92 newvc:288-312 uc:210-221", "encode transmit")
