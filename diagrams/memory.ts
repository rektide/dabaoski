import { arrow, box, dot, group, left, panel, path, repeat, right, text, type Plate } from "./draw.ts"

const layout = "crates/baosk-store/src/layout.rs"
const store = "crates/baosk-store/src/wasefire.rs · RramPageStorage"
const crypto = "services/baosk-crypto-svc/src/main.rs"
const env = "crates/baosk-env/src/lib.rs"
const pinout = "lebaosite/design/pinout/features0.gpt63a.md"

export const memory: Plate[] = [
  {
    id: "G1", title: "Where the 44 KiB starts", status: "Data slots · 12× detail", pair: "G2",
    caption: "Count from the start of the application’s keystore range. The first 128 slots occupy 4 KiB. Magnify that strip and you can see the five-slot gap between the BIO reservation and the store.",
    description: "The application range is absolute slots 384 through 1919. Relative to the application, slots 0 through 122 belong to BIO, 123 through 127 are a gap, and 128 through 1535 are reserved for the store. Each slot is 32 bytes. All end labels are exclusive.",
    sources: [layout+" · DABAO_BIO_RESERVED_SLOTS, BAOSK_SLOT_RANGE","campaign/rram-encrypted-kv-store.mdx · Exact RRAM Slot Geometry",pinout+" · Storage, reset and capacity"],
    drawing: [
      left(20,31,"App-relative slots","label"),right(440,31,"48 KiB","digit"),
      left(20,65,"0","code"),left(64,65,"128","code"),right(440,65,"1536","code"),
      box(20,75,35,53,"wash edge"),box(55,75,385,53,"shade edge"),text(248,108,"Store · 1,408 slots · 44 KiB","label"),
      path("M20 129V200M55 129L440 200","rule dash"),
      left(32,180,"×12","digit signal"),right(440,156,"First 4 KiB","code"),
      box(20,201,403.59375,40,"wash edge"),box(423.59375,201,16.40625,40,"paper edge"),
      repeat(4,i=>path(`M${427+i*3.28} 202v38`,"rule")),
      text(201,227,"BIO · 0 to 122","label"),
      path("M431 243V263H389","wire"),right(382,269,"Gap · 123 to 127","code"),
      left(20,295,"1 slot = 32 B","note"),right(440,295,"End: 1536 exclusive","note"),
    ].join("\n")
  },
  {
    id: "G2", title: "Inside a storage page", status: "Storage magnification", pair: "G1",
    caption: "One storage page is 64 slots. The first store slot is app slot 128, or absolute slot 512. Its first two 4-byte words form the page header. The rest of the page is log space.",
    description: "The reserved 44 KiB divides into 22 virtual storage pages of 2 KiB. Page zero spans store-local slots 0 to 63 or app-relative 128 to 191. Each 32-byte slot contains eight 4-byte words. Two header words leave 510 of the page’s 512 words, before log overhead.",
    sources: [layout+" · to_dabao_app_slot, VIRTUAL_PAGE_SIZE",store,"services/baosk-xous-keystore/src/lib.rs · DabaoKeystoreBackend"],
    drawing: [
      left(21,31,"22 pages × 2 KiB","label"),right(439,31,"44 KiB","digit"),
      `<g data-lens="pages">${repeat(22,i=>box(21+19*i,45,18,28,i===0?"wash edge":"shade edge"))}</g>`,
      `<g data-lens="zoom">${path("M21 74V107M39 74L184 107","rule dash")}</g>`,
      repeat(64,i=>box(21+21*(i%8),108+14*Math.floor(i/8),16,11,i===0?"wash edge":"shade edge",1)),
      `<g data-lens="labels">${left(209,125,"Page 0","head")+left(209,154,"8 × 8 slots")+left(209,181,"Store 0–63","code")+left(209,206,"App 128–191","code")+left(292,255,"Slot 0 · 32 B","code")}</g>`,
      path("M20 113H10V249H21","request"),
      repeat(8,i=>box(21+i*32,233,32,32,i<2?"wash edge":"shade edge")),
      path("M21 271V277H85V271","request"),left(22,298,"Header","note signal"),right(438,295,"8 words × 4 B","note"),
    ].join("\n")
  },
  {
    id: "G3", title: "Why 2 KiB takes three entries", status: "Optional large blobs", pair: "G2",
    caption: "An encrypted value must fit in 1,023 bytes. The nonce and tag take 28, leaving 995 for data. A full 2 KiB shared array therefore spills into a third entry.",
    description: "Each entry adds a fresh 12-byte nonce and a 16-byte tag. Split 2,048 bytes into 995, 995 and 58. Encrypted values occupy 1,023, 1,023 and 86 bytes before database overhead. These are logical entries, not storage pages or per-account allocations.",
    sources: ["crates/baosk-store/src/crypto.rs · encrypted_large_blob_sharding_respects_995b_aead_limit", "crates/baosk-env/tests/large_blobs_rram.rs · 2,048 B fixture"],
    drawing: [
      left(21,33,"One full value","label"),right(439,33,"1,023 B","digit"),
      box(21,51,92,58,"wash edge"),box(113,51,234,58,"shade edge"),box(347,51,92,58,"wash edge"),
      text(67,74,"12","digit"),text(230,74,"995","digit"),text(393,74,"16","digit"),
      text(67,100,"nonce","note"),text(230,100,"encrypted data","note"),text(393,100,"tag","note"),
      text(230,133,"Field widths enlarged for labels","note"),
      path("M21 148H439","rule"),left(21,177,"Array split · bytes before wrapping","label"),
      ...[995,995,58].map((n,i)=>group(0,i*37,
        left(22,210,`#${i+1}`,"code")+box(66,190,306,25,"paper edge")+
        box(66,190,306*n/995,25,"shade edge")+right(437,210,String(n),"digit"))),
    ].join("\n")
  },
  {
    id: "G4", title: "One sheet, two readers", status: "Illustrated Xous loan", pair: "G2",
    caption: "The valid length describes three bytes of interest. It doesn’t crop a memory mapping. During this read-only loan the borrower can see both words, and the sender loses its old mapping until return.",
    description: "A hypothetical 4,096-byte Xous memory page starts with SUN and ends with MOON. Before the loan the sender reads it, during the loan the borrower reads the whole page, and after return the sender reads it again. This is not a storage page or a presence message.",
    sources: ["blog/wave0/xous0.gpt63a.md · Scene two and Evidence and limits","blog/kit/xous/lamps.ts · SUN / MOON","Xous ce9a96e1 · kernel/src/services.rs · memory lending"],
    drawing: [
      path("M20 21H163L188 46V289H20Z","paper edge"),path("M163 21V46H188"),box(34,38,79,37,"wash",3),
      text(73,64,"SUN","digit"),left(36,98,"valid: 3 B","code signal"),
      repeat(5,i=>path(`M37 ${120+i*19}H170`,"rule dash")),
      left(37,231,"4,096 B","code"),left(37,269,"MOON","digit"),
      left(215,37,"Who can read?","head"),
      ...[["Before","Sender"],["On loan","Borrower"],["Returned","Sender"]].map(([a,b],i)=>group(0,i*81,
        dot(229,89,10,i===1?"wash edge":"shade edge")+(i<2?path("M229 100V159","rule"):"")+
        left(256,82,a,"note")+left(256,108,b,"label"))),
    ].join("\n")
  },
  {
    id: "H1", title: "Where the work happens", status: "Full worker · Dabao", pair: "A2",
    caption: "CTAP uses local hashing and can see decrypted store values. It delegates AES and signing. Keeping generated signing scalars inside the vault is a narrower claim than keeping all secrets there.",
    description: "CTAP uses local SHA-256, HMAC and HKDF. Crypto performs AES with Zkn and uses ComboHash for ECDSA hashing in this board profile. Crypto wraps signing handles; Store encrypts persistent values. Both use ChaCha20-Poly1305 under separate key domains.",
    sources: ["crates/baosk-crypto/src/opensk_impl.rs · DelegatedCrypto",crypto+" · ActiveVaultHashers, ZknAes256Block","crates/baosk-store/src/key_wrap.rs · KEYSTORE_DOMAIN","campaign/zkn-aes.mdx · §3"],
    drawing: [
      box(16,17,428,59,"wash edge",5),left(32,53,"CTAP","label"),right(428,53,"SHA-256 · HMAC · HKDF","code"),
      arrow(119,76,119,122),arrow(341,76,341,122),left(134,106,"IPC","code signal"),left(356,106,"IPC","code signal"),
      box(16,123,206,173,"shade edge",6),box(238,123,206,173,"shade edge",6),
      text(119,155,"Crypto","head"),text(341,155,"Store","head"),
      text(119,185,"Zkn · AES"),text(119,211,"ComboHash · SHA-2"),
      text(341,185,"Encrypted KV"),text(341,211,"RRAM slots"),
      path("M30 226H208M252 226H430","rule"),
      text(119,251,"Wraps handles","note"),text(341,251,"Wraps values","note"),
      text(119,279,"baosk-crypto-v1","code"),text(341,279,"baosk-store-v1","code")
    ].join("\n")
  },
  {
    id: "H2", title: "One engine, two streams", status: "Illustrated interleave", pair: "H1",
    caption: "Each batch brings its own chaining state. The driver writes it in, runs the compression, reads it back and clears the working windows. Stream A can resume after B without borrowing B’s state.",
    description: "A SHA-256 stream brings 32 bytes of state to ComboHash, B uses the SHA-384 path with 64 bytes of state, then A resumes with its updated state. These are internal state lengths, not digest lengths. The software-sha2 feature selects another backend.",
    sources: ["services/baosk-xous-sha2/src/driver.rs · compress256, compress512, run_batch", crypto+" · ActiveVaultHashers", "campaign/combohash-sha2.mdx · §3"],
    drawing: [
      left(20,34,"A · SHA-256","label"),right(440,34,"B · SHA-384","label"),
      left(20,60,"32 B state","note"),right(440,60,"64 B state","note"),
      box(153,83,154,196,"paper edge",8),text(230,110,"ComboHash","label"),
      path("M59 78V288M401 78V288","rule dash"),
      ...[0,1,2].map(i=>group(0,52*i,box(171,124,118,37,i===1?"shade edge":"wash edge",4)+
        text(230,149,["A · first","B","A · next"][i],"code")+
        (i===1?arrow(401,133,307,133,"reply")+arrow(307,152,401,152,"reply"):arrow(59,133,153,133)+arrow(153,152,59,152)))),
      path("M59 152V237","request heavy"),dot(59,152,6,"paper edge"),dot(59,237,6,"paper edge"),
      text(106,201,"save","note signal"),text(230,301,"Time runs down","note")
    ].join("\n")
  },
  {
    id: "H3", title: "Same handle, larger reply", status: "Experimental vault", pair: "F1",
    caption: "Both ML-DSA variants wrap a 32-byte seed in a 60-byte handle. Public keys and signatures grow independently. These are raw object sizes, not support for post-quantum passkeys over USB.",
    description: "ML-DSA-44: 60-byte handle, 1,312-byte public key, 2,420-byte signature. ML-DSA-65: 60, 1,952 and 3,309 bytes. Bars share a scale starting at zero and exclude IPC and protocol framing.",
    sources: ["crates/baosk-crypto/src/pqc.rs · ML_DSA_44, ML_DSA_65", "services/baosk-crypto-svc/Cargo.toml · ml-dsa", "campaign/experimental-ml-dsa-stack.mdx · §6"],
    drawing: [
      left(20,33,"ML-DSA · bytes","label"),right(440,33,"Raw sizes","code"),
      ...[[60,60],[1312,1952],[2420,3309]].map(([a,b],i)=>group(0,81*i,
        left(20,65,["Seed handle","Public key","Signature"][i],"code")+
        [a,b].map((n,j)=>group(0,j*24,left(22,90,j?"65":"44","note")+box(61,75,n*0.09,17,j?"shade edge":"wash edge")+right(438,90,String(n),"code"))).join(""))),
      path("M61 70V115 M61 151V196 M61 232V277","rule")
    ].join("\n")
  },
  {
    id: "H4", title: "Four programs in RRAM", status: "Target build study", pair: "G1",
    caption: "This is the executable budget, separate from the 44 KiB data store. The packaging study’s four padded payloads plus 8,720 bytes of headers and signatures total 746,000 bytes. No board run is implied.",
    description: "One abort-profile build with in-progress IPC changes. Store 128 KiB, Presence 116, Crypto 180, CTAP 296. Together they occupy 180 pages of 4 KiB. With overhead, 728.52 KiB of the 872.75 KiB budget is used; 144.23 KiB remains. The grid groups pages by size, not address.",
    sources: ["docs/XOUS_PACKAGING_ANALYSIS.md §1.1–1.2 · working-copy baseline",pinout+" · Build and packaging","campaign/upstream-signed-recipes-and-hil.mdx · byte budgets"],
    drawing: [
      left(20,32,"Padded payloads · KiB","label"),right(440,32,"4 KiB per cell","code"),
      ...[["Store",32,"128"],["Presence",29,"116"],["Crypto",45,"180"],["CTAP",74,"296"]].map(([name,n,k],i)=>group(0,45*i,
        left(20,74,String(name))+repeat(+n,j=>box(119+7*(j%37),54+13*Math.floor(j/37),5.2,10,i%2?"return":"signal"))+
        right(440,74,String(k),"digit"))),
      path("M20 226H440","rule"),left(20,253,"720 KiB + overhead","code"),right(440,253,"872.75 KiB max","code"),
      box(20,270,420,19,"paper edge"),box(20,270,350.59,19,"shade edge"),
      box(366.5,270,4.09,19,"signal"),
    ].join("\n")
  },
  {
    id: "I1", title: "Eight bytes to GetInfo", status: "Layout + board report", pair: "A3",
    caption: "The first eight bytes of an illustrative 64-byte report, in hex. Below: version and algorithm highlights reported for the earlier X6PKYD full worker. A capability reply says nothing about which accounts are present.",
    description: "The first four bytes hold the channel, shown as cc placeholders. Byte four is 90, CTAPHID CBOR. Bytes five and six give length one; byte seven is command 04, GetInfo. The historical board reported FIDO_2_0 and FIDO_2_1, ES256 and ES384.",
    sources: ["blog/wave0/ctap0.gpt63a.mdx · Where OpenSK meets Xous", "docs/BUILD_AND_FLASH.md §7.5 · fido2-token -I",pinout+" · Build identities"],
    drawing: [
      left(20,33,"Request · hex","label"),right(440,33,"offsets 0–7","code"),
      ...["cc","cc","cc","cc","90","00","01","04"].map((v,i)=>box(22+52*i,57,52,57,(i<4?"paper":i===7?"shade":"wash")+" edge")+text(48+52*i,93,v,"digit")),
      path("M22 121V130H230V121 M235 121V130H279V121 M287 121V130H381V121 M390 121V130H438V121"),
      text(126,155,"Channel","note"),text(257,155,"CBOR","note"),text(334,155,"Length","note"),text(414,155,"Cmd","note"),
      path("M415 165V182H337","reply"),arrow(357,182,326,182,"reply"),right(313,189,"GetInfo","code return"),
      box(20,210,420,83,"shade edge",6),left(36,239,"Reported reply · X6PKYD","label"),
      left(36,271,"FIDO_2_0 · FIDO_2_1","code"),right(424,271,"ES256 / ES384","code")
    ].join("\n")
  },
  {
    id: "I2", title: "A match in the lab", status: "Host test · CTAP 2.2 helper", pair: "I1",
    caption: "The two calculations agree in a host test. One was called directly, the other through simulated HID. That leaves a missing step: requesting hmac-secret-mc during registration on the device.",
    description: "A direct call to the opt-in hmac-secret-mc helper and an OpenSK GetAssertion with hmac-secret produce the same PRF bytes for matching inputs in a test. The pinned MakeCredential wire path does not invoke the helper.",
    sources: [env+" · ctap22_hmac_secret_mc_over_vault_crypto_matches_opensk_get_assertion_prf","blog/wave0/ctap0.gpt63a.md · Where to look before strengthening a claim","campaign/ctap22-and-sk-keys.mdx · §3"],
    drawing: [
      text(230,34,"Matching test inputs","label"),path("M230 46V59H118 M230 59H342"),arrow(118,59,118,88),arrow(342,59,342,88,"reply"),
      panel(14,89,208,"Direct helper","hmac-secret-mc","wash"),
      panel(238,89,208,"Mock HID","hmac-secret","shade"),
      text(118,181,"Rust call","code"),text(342,181,"GetAssertion","code"),
      repeat(8,i=>box(26+23*i,197,21,27,["wash edge","shade edge","paper edge"][i*i%5%3])+box(250+23*i,197,21,27,["wash edge","shade edge","paper edge"][i*i%5%3])),
      text(230,218,"=","digit"),text(230,259,"Equal output bytes","label"),
      text(230,286,"Registration over USB still missing","note")
    ].join("\n")
  },
  {
    id: "I3", title: "Which client can ask?", status: "Algorithm vocabulary", pair: "I1",
    caption: "A key can offer more algorithms than an application knows how to request. In particular, OpenSSH’s security-key ECDSA type names P-256. A P-384 software key is a different thing.",
    description: "ES256, COSE minus seven, corresponds to ecdsa-sk. ES384, minus 35, has no matching OpenSSH security-key type. Ed25519, minus eight here, corresponds to ed25519-sk and requires an opt-in build. These are type relationships, not an interoperability test.",
    sources: ["campaign/ctap22-and-sk-keys.mdx · Clearing Up -sk","services/baosk-ctap-svc/Cargo.toml · ed25519","OpenSSH · ssh -Q key · local security-key types"],
    drawing: [
      left(22,37,"CTAP / COSE","label"),right(438,37,"OpenSSH · -sk","label"),
      ...[["ES256","−7","ecdsa-sk"],["ES384","−35","No type"],["Ed25519","−8","ed25519-sk"]].map(([key,alg,type],i)=>
        group(0,70*i,box(20,58,165,48,"wash edge",5)+left(31,89,key,"label")+right(173,89,alg,"code")+
          (i===1?path("M185 82H219M246 82H274","rule dash")+path("M225 74L240 90M240 74L225 90","request"):path("M185 82H274","reply"))+
          box(275,58,165,48,i===1?"paper edge":"shade edge",5)+text(357,89,type,"code"))),
      left(20,283,"Ed25519 is opt-in here.","note"),right(438,283,"Type map","code")
    ].join("\n")
  },
  {
    id: "I4", title: "Who handles the command?", status: "Optional vendor hooks", pair: "I2",
    caption: "The environment gets first look. If there’s no enabled handler, OpenSK’s normal parser takes over. The proposed identity operation in the early PDS story has no assigned handler here.",
    description: "The optional vendor dispatcher handles enabled commands 0x40 for telemetry, 0x41 for provisioning and 0x42 for a separate signing operation. Standard, disabled or unassigned commands pass through. Pass-through does not imply a command is supported.",
    sources: ["crates/baosk-vendor/src/lib.rs · process_vendor_command",env+" · process_vendor_command","campaign/attestation-and-vendor-commands.mdx · Figure 1","campaign/sovereign-silicon-tranquil-pds.mdx · Layer 3"],
    drawing: [
      text(230,34,"CTAP command","head"),arrow(230,46,230,75,"wire"),
      box(61,76,338,49,"paper edge",24),text(230,107,"Vendor handler enabled?","label"),
      path("M230 125V145H118 M230 145H342"),arrow(118,145,118,184),arrow(342,145,342,184,"reply"),
      left(132,170,"Yes","code signal"),left(356,170,"No","code return"),
      box(15,185,207,111,"wash edge",6),box(238,185,207,111,"shade edge",6),
      ...["0x40 · Telemetry","0x41 · Provision","0x42 · Signing"].map((s,i)=>left(33,215+i*29,s,"code")),
      text(342,216,"OpenSK","label"),text(342,244,"Normal parser"),text(342,272,"may reject it","note")
    ].join("\n")
  }
]
