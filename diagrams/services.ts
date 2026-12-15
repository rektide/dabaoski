import { arrow, box, dot, group, lanes, left, message, panel, path, repeat, right, text, type Plate } from "./draw.ts"

const ctap = "services/baosk-ctap-svc/src/main.rs"
const presence = "services/baosk-presence-svc/src/main.rs"
const hardware = "services/baosk-presence-svc/src/hardware.rs"
const features = "services/baosk-presence-svc/Cargo.toml"
const draft = "campaign/presence-without-async.mdx · figures 2–3"
const xous = "blog/wave0/xous0.gpt63a.mdx · The reply that beats your finger"

export const services: Plate[] = [
  {
    id: "A1", title: "One chip, four processes", status: "Full worker", pair: "A2",
    caption: "Start at the computer. The USB service belongs to Xous. Of the four application processes below the line, only CTAP runs OpenSK.",
    description: "A computer sends HID reports through usb-bao1x to CTAP. OpenSK and BaoskEnv run together there. CTAP calls three peer processes: Store for persistent values, Presence for a check, and Crypto for signing. Arrows show requests; replies are omitted.",
    sources: [ctap+" · main, run_opensk_service", "docs/XOUS_PACKAGING_ANALYSIS.md §4.1 · T2", "campaign/zero-crypto-in-the-usb-parser.mdx · Four processes"],
    drawing: [
      box(22, 22, 103, 49, "shade edge", 4), path("M14 75H133L125 82H22Z","paper edge"),
      text(74, 53, "Host", "label"), arrow(135, 49, 249, 49), text(192, 38, "HID", "code signal"),
      panel(250, 16, 192, "usb-bao1x", "Xous service"),
      path("M16 101H444", "rule dash"), left(20, 128, "APPS", "code"),
      path("M346 80V101H230", "request"), arrow(230,101,230,124),
      panel(102, 125, 256, "CTAP", "OpenSK + BaoskEnv", "wash"),
      path("M230 189V210H83V216 M230 210H377V216", "request"),
      dot(230,210,4,"signal"), ...[83,230,377].map(x => arrow(x,210,x,232)),
      panel(16,233,134,"Store","read / write","shade"), panel(163,233,134,"Presence","check","shade"), panel(310,233,134,"Crypto","sign","shade"),
    ].join("\n")
  },
  {
    id: "A2", title: "What comes back?", status: "Service contracts", pair: "A1",
    caption: "Read each pair across. CTAP decides when to request a signature. The vault gets a handle and a message, not a report from the touch sensor.",
    description: "The same CTAP process asks Store for a record and receives its value, asks Presence to start a check and can receive a later event, and sends Crypto a key handle plus bytes to receive a signature. These are examples of interfaces, not a trace.",
    sources: [ctap+" · run_opensk_service", "services/baosk-store-svc/src/lib.rs · StoreClient", "crates/baosk-crypto/src/opensk_impl.rs · CryptoTransport", presence+" · notify_listener"],
    drawing: [
      box(15, 18, 92, 276, "wash edge", 6), text(61,145,"CTAP","label"), text(61,168,"OpenSK","note"),
      ...[["Store","record key","value"],["Presence","begin check","later event"],["Crypto","handle + bytes","signature"]].map(([name,a,b],i) =>
        group(0,i*97, box(321,18,124,82,"shade edge",5)+text(383,66,name,"label")+
          arrow(107,48,321,48)+text(214,38,a,"signal")+arrow(321,69,107,69,"reply")+text(214,91,b,"return")))
    ].join("\n")
  },
  {
    id: "A3", title: "Two builds can ping", status: "Build selection", pair: "I1",
    caption: "The CTAP service defaults to bring-up. Its INIT reply even sets the CBOR bit, but the responder only handles INIT and short PING. Ask for GetInfo to exercise the command path.",
    description: "Both builds connect to Store, Presence and Crypto. With ctap-bringup enabled, the default worker runs BringupResponder. With that feature off, the full worker constructs OpenSK and handles CTAP 2.1 commands.",
    sources: ["services/baosk-ctap-svc/Cargo.toml · default",ctap+" · main", "crates/baosk-usb/src/bringup.rs · process_packet, resp[23]"],
    drawing: [
      text(230,35,"baosk-ctap-svc","digit"), text(230,62,"Connect to Store, Presence & Crypto"),
      path("M120 96H340"),arrow(120,96,120,126,"wire"),arrow(340,96,340,126,"wire"),
      ...[["ON · default","Responder","INIT + short PING","No OpenSK","wash"],["OFF","OpenSK","INIT + PING","GetInfo and more","shade"]].map(([toggle,name,test,result,tint],i) =>
        group(220*i,0,box(17,127,206,169,`${tint} edge`,6)+text(120,155,toggle,"code")+text(120,193,name,"head")+path("M31 209H209","rule")+text(120,239,test)+text(120,273,result,"label"))),
      box(155,81,150,30,"paper"), text(230,101,"ctap-bringup","code"),
    ].join("\n")
  },
  {
    id: "A4", title: "Who’s still listening?", status: "Full worker", pair: "E3",
    caption: "Zoom in on CTAP. Two producers feed one inbox even during a presence check. The worker can still receive a USB cancellation while someone reaches for the board.",
    description: "A reader thread blocks on Xous USB and forwards packets or errors. The CTAP main thread serves a callback for Presence. Both send MuxEvents into an mpsc channel. A single OpenSK worker consumes the events via MuxConsumer.",
    sources: [ctap+" · MuxEvent, MuxConsumer, run_opensk_service","crates/baosk-env/src/lib.rs · wait_with_timeout","blog/wave0/lead0.gpt63a.mdx · Who’s listening to the computer?"],
    drawing: [
      text(119,29,"Xous USB","label"), text(341,29,"Presence","label"),
      box(12,55,436,243,"paper edge",12),arrow(119,36,119,74),arrow(341,36,341,74,"reply"),
      panel(30,75,178,"Reader thread","packet or error","wash"),
      panel(252,75,178,"Main thread","callback event","shade"),
      path("M119 139V178H161","request"),arrow(145,178,169,178),path("M341 139V178H300","reply"),arrow(318,178,292,178,"reply"),
      ...["wash","paper","shade","wash"].map((style,i)=>box(170+i*30,162,29,32,`${style} edge`,3)),
      left(38,218,"CTAP","code"),right(422,218,"mpsc","code"),
      arrow(230,194,230,235,"wire"),box(77,236,306,44,"paper edge",22),text(230,265,"One OpenSK worker","label"),
    ].join("\n")
  },
  {
    id: "B1", title: "Keep the receipt", status: "Illustrated run", pair: "B2",
    caption: "Imagine the finger never lands. Which piece of paper disappears? The zero stays: it acknowledges the start of a check. Only the second message depends on a touch here.",
    description: "A ticket printed 0 is the reply to BeginCheck. A later envelope marked Confirmed is a separate callback to the registered listener. The ticket alone says nothing about a touch.",
    sources: [xous,"blog/kit/xous/slips.ts · Two slips",presence+" · BeginCheck, notify_listener"],
    drawing: [
      text(117,40,"Before touch","label"),text(340,40,"After touch","label"),
      path("M230 20V289","rule dash"),
      path("M47 64H185V126a14 14 0 0 0 0 28V217H47V154a14 14 0 0 0 0-28Z","wash edge"),
      path("M60 82H172M60 199H172","rule dash"),dot(116,140,40,"paper edge"),
      text(116,153,"0","number signal"),dot(116,141,3,"signal"),
      path("M252 120L340 61L428 120V217H252Z","shade edge"),
      path("M266 89H395L414 108V178H266Z","paper edge"),path("M395 89V108H414","wire"),
      text(340,135,"Confirmed","label return"),path("M252 144L340 183L428 144V217H252Z","shade edge"),
      path("M252 217L340 175L428 217","wire"),
      text(116,255,"Start receipt","label"),text(116,282,"Reply to BeginCheck","note"),
      text(340,255,"New message","label"),text(340,282,"To the listener","note"),
    ].join("\n")
  },
  {
    id: "B2", title: "The reverse address", status: "Xous sequence", pair: "B1",
    caption: "CTAP first gives Presence a 128-bit server ID. That return address fits in four 32-bit words. The last arrow is a new send, which can be dropped if the listener queue is full.",
    description: "Time runs down. CTAP registers its listener with Presence, then asks it to begin a check and receives zero. A later qualified touch can cause Presence to send Confirmed back to the CTAP listener. Registration acknowledgement omitted.",
    sources: [draft, "crates/baosk-presence/src/api.rs · encode_sid_words",ctap+" · event_sid",presence+" · notify_listener"],
    drawing: [
      lanes("CTAP","Presence"),message(97,"RegisterListener(SID)"),message(147,"BeginCheck"),message(194,"0 · check open",true),
      path("M137 228H177M283 228H323","rule dash"),text(230,234,"touch","label"), dot(368,228,8,"shade edge"),
      message(282,"Confirmed · callback",true)
    ].join("\n")
  },
  {
    id: "B3", title: "Only the first event counts", status: "State machine", pair: "B4",
    caption: "An outcome latches once per active check. A duplicate cannot produce a second notification. EndCheck clears the latch, whether or not an outcome arrived.",
    description: "Start idle and ignore events. BeginCheck arms the machine. Pending leaves it armed. The first confirmation or decline latches the result. EndCheck returns either active state to idle. The host test injects a confirmation while idle, one while armed, then a duplicate.",
    sources: ["crates/baosk-presence/src/lib.rs · PresenceStateMachine, simulated_hardware_event_driven_state_transitions",draft],
    drawing: [
      box(22,22,150,56,"paper edge",28), text(97,57,"Idle","head"),
      arrow(97,78,97,129),left(112,111,"BeginCheck","code signal"),
      box(22,130,150,56,"wash edge",8), text(97,166,"Armed","head"),
      arrow(97,186,97,237),left(112,218,"Confirm / decline","code signal"),
      box(22,238,150,56,"shade edge",8),text(97,273,"Latched","head"),
      path("M172 266H420V50H194 M172 158H420","reply"),arrow(201,50,172,50,"reply"),dot(420,158,4,"return"),
      right(406,40,"EndCheck","code return"), right(406,78,"Ignore idle events","note"),
      right(406,184,"Clear the latch","note"), right(406,290,"Ignore duplicates","note"),
    ].join("\n")
  },
  {
    id: "B4", title: "Already touching", status: "Host test · redrawn", pair: "B3",
    caption: "Arm the filter while the input is active. Three more active samples do nothing. After release it takes three consecutive active samples to confirm. The monitor’s nominal tick is 20 ms.",
    description: "Seven samples following a pre-held input: active, active, active, released, active, active, active. Release clears the guard; the new streak goes one, two, three. Only sample seven triggers. This is a logic example, not a measurement of physical latency.",
    sources: ["crates/baosk-presence/src/logic.rs · debounce_rejects_glitches_and_requires_release_if_preheld",hardware+" · BarePresenceHardware::set_check_active",presence+" · MONITOR_TICK_MS"],
    drawing: [
      left(20,36,"Armed while held","label"),right(440,36,"7 samples","code"),
      box(19,57,183,184,"wash",5),box(255,57,183,184,"shade",5),
      text(110,86,"Wait for release","note"),text(347,86,"Count fresh input","note"),
      repeat(7,i => path(`M${49+60*i} 101V225`,"rule dash")),
      path("M24 124H199V173H259V124H435","wire heavy"),
      repeat(7,i => dot(49+60*i,i===3?173:124,7,i===6?"return":"paper edge")+text(49+60*i,219,["–","–","–","0","1","2","3"][i],"digit")),
      box(209,135,40,23,"paper"),text(229,153,"off","note"),path("M409 229V270H360","reply"),arrow(378,270,349,270,"reply"),
      text(275,277,"Confirmed","label return"),left(20,276,"Streak count","note"),
    ].join("\n")
  },
  {
    id: "C1", title: "The last two contacts", status: "Bare Dabao · v3c", pair: "C2",
    caption: "With USB-C on the left and components facing you, look at the right end of the top row. Bare presence senses PB12 beside ground. Neither onboard button is the touch input.",
    description: "Schematic edge detail, not to scale. On the top row, left to right: contact 35 is PB5, 29 is PB1, 26 is PB12 and 25 is GND. The bare-board selection uses the last pair and drives no LED.",
    sources: ["lebaosite/dabao/presence.svg · component-side locator",hardware+" · DEFAULT_CAPTOUCH_PIN",features+" · board-dabao"],
    drawing: [
      left(22,33,"Top edge · component side","label"), path("M340 57V45H436V57","reply"),text(388,32,"Touch","code return"),
      box(37,72,400,157,"shade edge",9),box(14,137,52,60,"paper edge",5),path("M27 150V184M36 150V184","wire"),
      repeat(11,i=>box(53+i*35,72,27,38,i>8?"wash edge":"paper edge",3)+dot(66.5+i*35,95,6,"ink")),
      box(358,66,80,51,"request",6),
      ...[[0,35,"PB5"],[6,29,"PB1"],[9,26,"PB12"],[10,25,"GND"]].map(([i,n,s],j)=>{
        const x=66.5+Number(i)*35, X=[117,246,332,408][j]
        return path(`M${x} 111V119L${X} 145V166`)+text(X,188,String(s),"code")+text(X,212,String(n),"note")
      }),
      left(22,267,"USB-C left","code"),right(438,267,"Bare · no LED","code return"),text(230,294,"Selected contacts only · schematic","note"),
    ].join("\n")
  },
  {
    id: "C2", title: "Choose the hardware", status: "Build precedence", pair: "C1",
    caption: "Read from the top and take the first enabled row. The presence service has no Cargo defaults. Its board-dabao feature selects bare-presence unless an override wins.",
    description: "Development auto-confirmation overrides all physical modes. GPIO selects an external PB1 button and PB5 LED. BIO selects external PB1 capacitive touch and PB5 RGB light. Bare uses PB12 with no light. With no backend, PendingHardware never confirms.",
    sources: [features+" · [features]",hardware+" · backend selection", "services/baosk-presence-svc/README.md · Hardware Modes"],
    drawing: [
      left(44,34,"Mode","label"),left(188,34,"Input","label"),left(349,34,"Light","label"),
      arrow(23,54,23,285,"wire"),
      ...[["Dev only","Automatic","None"],["GPIO","PB1 switch","PB5 LED"],["BIO","PB1 touch","PB5 RGB"],["Bare","PB12 touch","None"],["Fallback","Pending","None"]].map(([a,b,c],i)=>
        group(0,i*50,box(36,49,411,46, i===3?"shade edge":i===0?"wash":"paper",4)+left(47,79,a,"label")+left(188,79,b)+left(349,79,c)+path("M37 97H445","rule"))),
    ].join("\n")
  },
  {
    id: "C3", title: "A light on the laptop", status: "Two optional paths", pair: "C4",
    caption: "Both paths aim at the host’s Scroll Lock light. On the pinned stock Xous build, use the serial route: the direct keyboard path needs the upstream mapping fix described as UP-10.",
    description: "Presence can send CDC-ACM status to baosk-monitor on Linux, which mirrors events to the host LED via sysfs. Separately, optional keyboard HID signalling from the board needs corrected firmware. Neither feature supplies a presence decision.",
    sources: ["services/baosk-presence-svc/README.md · Scroll Lock", "crates/baosk-monitor/README.md · watch --scroll-lock", "docs/UPSTREAM_ISSUES.md · UP-10"],
    drawing: [
      box(134,14,192,43,"shade edge",22),text(230,42,"Presence","label"),
      path("M166 57V72H115V92","reply"),path("M293 57V72H345V92","request dash"),
      text(115,115,"USB serial","label return"),text(345,115,"Keyboard HID","label signal"),
      arrow(115,125,115,155,"reply"),arrow(345,125,345,155,"request dash"),
      panel(17,156,196,"baosk-monitor","Linux · sysfs","shade"),panel(247,156,196,"Direct blink","needs UP-10 fix","wash"),
      path("M115 220V271H150","reply"),arrow(129,271,160,271,"reply"),
      path("M345 220V271H308","request dash"),arrow(327,271,300,271,"request"),
      box(161,246,138,50,"paper edge",6),dot(180,271,7,"return"),text(238,277,"Scroll Lock","note"),
    ].join("\n")
  },
  {
    id: "C4", title: "Two reports of waiting", status: "Optional observers", pair: "A4",
    caption: "FIDO keepalive belongs to the protocol. The optional CTAP wrapper observes that traffic. A separate opt-in serial stream can report what Presence is doing, even on a board with no light.",
    description: "CTAP sends FIDO HID keepalives such as UPNEEDED to the client; an optional observer logs transitions. Presence can send UpPrompt via USB CDC-ACM to a host monitor. These are parallel examples, not a synchronized pair or proof of touch.",
    sources: [ctap+" · LogKeepaliveObserver", "crates/baosk-hid-keepalive/README.md · observation", "crates/baosk-signal/README.md · SignalLevel", presence+" · on_up_prompt"],
    drawing: [
      path("M230 14V298","rule dash"),
      ...[["CTAP","FIDO HID","UPNEEDED","Client","Observer optional","wash"],["Presence","USB serial","UpPrompt","Monitor","Stream optional","shade"]].map(([name,wire,ev,host,note,fill],i) =>
        group(230*i,0,box(20,16,190,46,`${fill} edge`,6)+text(115,46,name,"label")+
          arrow(115,62,115,103,i?"reply":"request")+text(115,126,wire,"label")+
          path("M38 144H192L200 157L192 170H38L30 157Z",`${fill} edge`)+text(115,163,ev,"code")+
          arrow(115,171,115,210,i?"reply":"request")+box(29,211,172,44,"paper edge",22)+text(115,240,host,"label")+text(115,287,note,"note"))),
    ].join("\n")
  }
]
