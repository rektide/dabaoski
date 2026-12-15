import { arrow, box, dot, group, lanes, left, message, panel, path, repeat, right, text, type Plate } from "./draw.ts"

const everyday = "blog/wave0/using-a-key0.gpt63a.mdx"
const ctap = "blog/wave0/ctap0.gpt63a.mdx"
const system = "blog/wave0/system0.gpt63a.md"
const cancel = "crates/baosk-env/src/lib.rs · user_presence_can_be_canceled_via_ctaphid_cancel"
const accounts = "crates/baosk-env/tests/ctap21_extensions.rs · ctap21_cred_protect_levels_and_credential_management_over_rram"

export const ceremonies: Plate[] = [
  {
    id: "D1", title: "What stays behind?", status: "Illustrated sign-in", pair: "D2",
    caption: "Unplugging takes away the ability to answer the next challenge with this key. It usually leaves the current session open. Sign out on the borrowed computer.",
    description: "After sign-in, the site retains the public key and credential ID. The browser usually holds a session cookie. The physical key travels with you, carrying the ability to sign again. The site can still ask for another check.",
    sources: [everyday+" · What stays behind", "blog/wave0/using-a-key0.gpt63a.md · Evidence for the interlude"],
    drawing: [
      path("M63 52V258","rule dash"),
      box(23,22,80,28,"shade edge",4),box(23,54,80,28,"shade edge",4),
      dot(35,36),dot(35,68),path("M57 36H92M57 68H92"),
      box(20,122,86,61,"paper edge",5),path("M20 140H106"),dot(30,131,2.5),dot(40,131,2.5),dot(50,131,2.5),
      path("M33 155H91M33 168H71","reply"),
      box(30,226,66,68,"wash edge",10),box(50,209,26,17,"paper edge"),path("M57 210V218M68 210V218"),
      dot(63,259,15,"paper edge"),dot(63,259,6,"signal"),
      ...[["Site","Public key + credential ID"],["Browser","Usually a session cookie"],["In your pocket","The key for next time"]].map(([a,b],i)=>
        group(0,100*i,left(132,48,a,"head")+left(132,74,b))),
      path("M125 99H442M125 200H442","rule"),path("M19 200H110","request dash")
    ].join("\n")
  },
  {
    id: "D2", title: "When the key can leave", status: "Session timeline", pair: "D1",
    caption: "The signing job ends before the browser’s session does. A site might require the key again for a sensitive change. Removing it and ending the session are separate acts.",
    description: "In this example the key is plugged in, signs an answer and can leave after sign-in. The website session begins when the answer is accepted and lasts until sign-out. Time flows left to right; lengths are illustrative.",
    sources: [everyday+" · The next time, the site asks a fresh question", "blog/wave0/using-a-key0.gpt63a.md · session limits"],
    drawing: [
      left(24,38,"Key connected","label"),box(24,57,257,39,"wash edge",5),
      dot(131,76,8,"signal"),path("M131 85V114","request"),text(131,137,"Signs","code signal"),
      path("M281 45V263","rule dash"),left(295,83,"Unplug","code"),
      left(24,185,"Site session","label"),box(183,199,250,39,"shade edge",5),
      path("M183 155V199","reply"),left(192,176,"Accepted","code return"),
      dot(433,219,7,"return"),right(437,264,"Sign out","code"),
      arrow(23,280,437,280,"wire"),left(23,268,"Time","note")
    ].join("\n")
  },
  {
    id: "D3", title: "Whose PIN is it?", status: "Two example flows", pair: "D4",
    caption: "A site can add a key after a password, or ask for a passkey with local verification. Touch shows someone responded (UP). Verification (UV) is a separate claim. The key’s PIN belongs in the system prompt.",
    description: "In a second-factor example the site checks a password, then requests a signed answer with presence. In a passwordless example the authenticator checks a local PIN through the client and signs with verification. The website learns the verification result, not the PIN.",
    sources: [ctap+" · What the PIN changes", "lebaosite/design/pinout/features0.gpt63a.md · Presence and verification"],
    drawing: [
      path("M230 21V288","rule dash"),
      ...[["Second factor","Website","Checks password","Security key","Touch · UP","wash"],["Passkey","Security key","Checks local PIN","Signed answer","Reports UV","shade"]].map(([title,a,b,c,d,fill],i)=>
        group(230*i,0,text(115,39,title,"label")+panel(16,61,198,a,b,fill)+arrow(115,125,115,171,i?"reply":"request")+
          panel(16,172,198,c,d,fill)+text(115,275,i?"No PIN to site":"Then a signature","code"))),
    ].join("\n")
  },
  {
    id: "D4", title: "What the key signs", status: "WebAuthn assertion", pair: "D3",
    caption: "The browser knows the origin. The key sees a hash of the client data and gets the relying party ID separately. The site checks the signed answer and the original client data.",
    description: "The key builds authenticatorData with the RP ID hash, flags and counter, plus optional fields. The client hashes the original clientDataJSON, which includes the challenge, origin and type. The key signs authenticatorData followed by the 32-byte SHA-256 digest.",
    sources: [ctap+" · What did the key actually sign?", system+" · Trip back", "WebAuthn Level 3 §6.1, §7.2"],
    drawing: [
      text(115,33,"Key","head"),text(345,33,"Client","head"),
      box(14,51,202,86,"shade edge",5),box(244,51,202,86,"wash edge",5),
      text(115,79,"RP ID hash"),text(115,103,"flags · counter"),text(115,126,"+ optional data","note"),
      text(345,79,"Challenge · origin"),text(345,103,"type · …"),text(345,126,"clientDataJSON","code"),
      arrow(115,137,115,189,"reply"),arrow(345,137,345,189),left(356,167,"SHA-256","note"),
      box(14,190,216,52,"shade edge"),box(230,190,216,52,"wash edge"),
      text(122,222,"authenticatorData","code"),text(338,222,"32-byte digest","code"),
      path("M15 252V262H445V252"),text(230,292,"Sign in this order","label")
    ].join("\n")
  },
  {
    id: "E1", title: "One account, then three", status: "Host test · redrawn", pair: "E2",
    caption: "Same site, same three discoverable credentials, no ID list. Adding user verification changes the eligible count from one to three. The client can ask for the remaining assertions.",
    description: "The Personal credential has credProtect level 1, Band level 2 and Venue level 3. Without verification only Personal qualifies. With PIN verification the reply reports three matches. Friendly account names are illustrative; the test uses automatic presence.",
    sources: [accounts,ctap+" · One, then three","blog/wave0/ctap0.gpt63a.md · What the numbers mean","lebaosite/pinout/sign-in.md · calendar account names"],
    drawing: [
      left(20,33,"Site only · no ID list","label"),right(439,32,"credProtect","code"),
      text(254,75,"No UV","code"),text(382,75,"With UV","code"),
      ...["Personal","Band","Venue"].map((name,i) =>
        group(0,i*53,path("M18 87H442","rule")+dot(40,113,16,"paper edge")+text(40,119,String(i+1),"code")+
          left(69,120,name,"label")+[254,382].map(x=>i===0||x===382?
            dot(x,113,16,"shade edge")+path(`M${x-8} 113l6 6 11 -13`,"reply"):
            path(`M${x-11} 113h22`,"wire")).join(""))),
      path("M18 246H442"),left(26,283,"Matches","label"),text(254,288,"1","number signal"),text(382,288,"3","number return")
    ].join("\n")
  },
  {
    id: "E2", title: "What a username changes", status: "Policy decision", pair: "E1",
    caption: "A username can let the site supply the exact credential ID. In the host example that makes Band usable without UV. Even with its ID, Venue still requires verification.",
    description: "Considering only credProtect for an otherwise matching credential: level 1 permits use. Level 2 permits use when the ID was supplied or the user was verified. Level 3 requires verification even when the ID was supplied.",
    sources: [accounts,"CTAP 2.2 §12.1 · credProtect",ctap+" · The difference a username makes"],
    drawing: [
      box(92,15,276,43,"shade edge",21),text(230,43,"User verified?","label"),
      path("M230 58V76H110V86 M230 76H350V86"),arrow(110,76,110,115,"reply"),arrow(350,76,350,115),
      left(125,103,"Yes","code return"),left(365,103,"No","code signal"),
      panel(14,116,192,"Levels 1, 2, 3","pass this rule","shade"),
      panel(254,116,192,"ID supplied?","for this credential","wash"),
      path("M350 180V201H173V219"),arrow(173,201,173,238,"wire"),arrow(350,180,350,238,"wire"),
      left(184,226,"Yes","code"),left(365,226,"No","code"),
      box(83,239,180,49,"paper edge",5),text(173,270,"Levels 1, 2","label"),
      box(277,239,146,49,"paper edge",5),text(350,270,"Level 1","label"),
    ].join("\n")
  },
  {
    id: "E3", title: "Which request got the reply?", status: "Host test + protocol", pair: "E4",
    caption: "CANCEL gets no reply of its own. The host test queues it on the registration channel, with presence always pending. The first CBOR reply carries 0x2D at offset seven.",
    description: "Client sends MakeCredential to OpenSK. During the wait for presence the client sends a matching CTAPHID_CANCEL. The cancellation error belongs to the outstanding MakeCredential. This shows simulated USB, not physical timing.",
    sources: [cancel,"blog/wave0/lead0.gpt63a.md · Source trail","CTAP 2.1 §11.2.9.1.5 · USB HID cancel"],
    drawing: [
      lanes("Client","OpenSK"),message(101,"MakeCredential"),
      path("M85 101H37V251H85","request"),dot(37,101,4,"signal"),dot(37,251,4,"signal"),
      box(134,122,192,37,"wash",18),text(230,146,"Presence pending","note"),
      message(196,"CTAPHID_CANCEL"),message(251,"0x2D · registration",true),
      text(230,286,"No reply to CANCEL","note"),
    ].join("\n")
  },
  {
    id: "E4", title: "Ways out of the wait", status: "OpenSK states", pair: "E3",
    caption: "A pending check can send a keepalive and loop. Confirmation lets registration continue; it doesn’t guarantee success. A matching cancel or an expired timer stops this attempt.",
    description: "For a MakeCredential request needing presence, OpenSK begins a check, then waits in slices of up to 100 ms with a 30-second overall timer. Pending loops. The illustrated exits are confirmation, matching cancel and timeout; cleanup ends the presence check.",
    sources: ["OpenSK 46a7593d · libraries/opensk/src/ctap/mod.rs:390–456","lebaosite/design/pinout/features0.gpt63a.md · Timing and cancellation",cancel],
    drawing: [
      left(24,36,"MakeCredential","label"), arrow(106,47,106,95,"wire"),
      box(18,96,178,64,"wash edge",32),text(107,123,"Waiting","label"),text(107,146,"for presence","note"),
      path("M196 128H425V56H161V76","request"),arrow(161,66,161,97),text(306,40,"Still pending","code signal"),
      text(312,86,"Keepalive","label"),text(312,110,"then wait again","note"),
      path("M106 160V185H386 M106 185H75"),dot(106,185),
      ...[["Confirm","Continue","shade"],["Cancel","0x2D","wash"],["30 s elapsed","Timeout","paper"]].map(([why,result,tint],i)=>
        group([75,230,386][i],0,arrow(0,185,0,225,"wire")+box(-63,226,126,69,`${tint} edge`,5)+text(0,252,why,"note")+text(0,280,result,"label"))),
    ].join("\n")
  },
  {
    id: "F1", title: "Inside the returning ID", status: "ES256 example", pair: "F2",
    caption: "The site returns the whole ID. OpenSK opens the outer record; the signing handle inside is still wrapped. Neither 241 nor 60 is a universal credential ID length.",
    description: "A non-discoverable ES256 example: 241 bytes comprise one version byte, 16 IV bytes, a 192-byte encrypted record and a 32-byte MAC. After decryption and decoding, one field is a 60-byte handle containing a 12-byte nonce, 32-byte encrypted scalar and 16-byte tag. Schematic, not a fixed offset.",
    sources: [system+" · Packing","crates/baosk-crypto/src/api.rs · wrapped handle sizes","blog/wave0/system0.gpt63a.mdx · What fits inside an ID"],
    drawing: [
      left(18,35,"Credential ID","head"),right(442,35,"241 bytes","digit"),
      ...[[18,74,"1","ver."],[92,71,"16","IV"],[163,194,"192","encrypted record"],[357,85,"32","MAC"]].map(([x,w,n,label],i)=>
        box(+x,53,+w,63,i===2?"wash edge":"paper edge")+text(+x+(+w)/2,79,String(n),"digit")+text(+x+(+w)/2,104,String(label),"note")),
      path("M163 117L18 190 M357 117L442 190","rule dash"),
      text(230,151,"Decrypt + decode","code signal"),text(230,178,"One field: 60-byte handle","label"),
      ...[[18,85,"12","nonce"],[103,226,"32","encrypted scalar"],[329,113,"16","tag"]].map(([x,w,n,label],i)=>
        box(+x,191,+w,68,i===1?"shade edge":"paper edge")+text(+x+(+w)/2,219,String(n),"digit")+text(+x+(+w)/2,245,String(label),"note")),
      text(230,292,"Non-discoverable · fields not to scale","note")
    ].join("\n")
  },
  {
    id: "F2", title: "Twice across the boundary", status: "ES256 example", pair: "F1",
    caption: "Import and signing are two trips. The same opaque handle crosses twice. Raw P-256 signing material is opened inside the vault; CTAP chooses the message.",
    description: "Focusing on two vault calls only: CTAP imports a wrapped handle and gets the public coordinates. Later it sends that handle again with bytes to sign, and receives a signature. Other calls for entropy and AES are omitted.",
    sources: ["crates/baosk-crypto/src/opensk_impl.rs · DelegatedEcdsaSecretKey","services/baosk-crypto-svc/src/lib.rs · XousCryptoTransport",system+" · Process boundaries"],
    drawing: [
      lanes("CTAP","Crypto"),message(98,"Import · handle"),message(149,"Public coordinates",true),
      path("M19 174H441","rule dash"),message(219,"Sign · handle + bytes"),message(271,"Signature",true),
      ...[98,219].map(y=>box(92,y-6,30,12,"wash edge",6)+dot(100,y,2.5,"signal"))
    ].join("\n")
  },
  {
    id: "F3", title: "Four reports fall short", status: "Byte budget", pair: "I1",
    caption: "A 64-byte HID report includes a header. Four reports leave room for just 234 payload bytes. Even the 241-byte example ID alone needs a fifth; a real request carries more.",
    description: "The initial header takes seven bytes, leaving 57. Three continuations each take five and carry up to 59, for 234 total. Seven ID bytes would remain in this capacity illustration. It is not a packet capture.",
    sources: [system+" · Trip back","crates/baosk-crypto/src/pqc.rs · ctaphid_packet_count"],
    drawing: [
      left(18,32,"64 bytes per report","label"),right(442,32,"Total","code"),
      ...[57,59,59,59,7].map((n,i)=>{
        const h = i?5:7
        return group(0,41*i, left(18,72,String(i+1),"digit")+box(50,49,288,32,"paper edge")+box(50,49,h*4.5,32,"wash edge")+
          box(50+h*4.5,49,n*4.5,32,"shade edge")+text(50+(h+n/2)*4.5,71,String(n),"code")+
          right(434,72,String([57,116,175,234,241][i]),"digit")+(i===4?text(215,71,"7 more bytes","note"):""))
      }),
      box(21,271,19,19,"wash edge"),left(49,287,"Header","note"),box(151,271,19,19,"shade edge"),left(179,287,"Payload used by ID alone","note")
    ].join("\n")
  },
  {
    id: "F4", title: "What survived a reboot?", status: "Reported board run", pair: "I1",
    caption: "On developer-mode Dabao X6PKYD the host supplied the saved IDs after a SoC reboot and verified fresh signatures. That earlier run predates PB12. It didn’t test discovery by site alone.",
    description: "Two discoverable credentials, ES256 and ES384, were registered. The host kept each ID and public key. After a reboot the host requested fresh assertions by ID and verified both. This is distinct from the illustrated non-discoverable ID and host simulation.",
    sources: ["docs/BUILD_AND_FLASH.md §7.5 · X6PKYD","scripts/ctap_verify.py · allow_list and verification","lebaosite/design/pinout/features0.gpt63a.md · Evidence ledger"],
    drawing: [
      left(22,33,"Dabao X6PKYD","label"),right(438,33,"SoC reboot","code"),
      panel(17,58,193,"Register","ES256 + ES384","wash"),arrow(210,90,249,90,"wire"),
      panel(250,58,193,"Host keeps","IDs + public keys","paper"),
      path("M18 157H144M316 157H442","rule dash"),text(230,163,"Board restarts","code signal"),
      path("M420 122V146M420 168V179","reply"),arrow(420,172,420,200,"reply"),
      panel(250,201,193,"Ask by ID","fresh challenges","paper"),arrow(250,233,211,233,"reply"),
      panel(17,201,193,"Verify both","on the host","shade"),
      text(230,294,"Earlier image · before PB12","note"),
    ].join("\n")
  }
]
