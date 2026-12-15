import { arrow, box, dot, group, left, path, repeat, right, text, type Plate } from "./draw.ts"

export const contrasts: Plate[] = [
  {
    id: "J1", title: "A reference or a record?", status: "Pinned OpenSK", pair: "F1",
    caption: "On the left the ID names a record the key can find by site. On the right the ID carries a wrapped record back to the key. A website should keep either ID exactly as received.",
    description: "In this implementation the discoverable credential uses a random 32-byte identifier and a record on the device. The non-discoverable version-one ID is a 241-byte envelope containing a wrapped record. Both paths still depend on device state.",
    sources: ["OpenSK 46a7593d · libraries/opensk/src/ctap/mod.rs:1064–1106","blog/wave0/system0.gpt63a.md · Packing","lebaosite/pinout/wrapped.md · Two kinds of ID"],
    drawing: [
      text(115,33,"Discoverable","label"),text(345,33,"Non-discoverable","label"),
      path("M230 15V297","rule dash"),
      box(17,56,196,88,"shade edge",5),text(115,86,"32-byte ID","digit"),
      repeat(16,i=>box(34+10*i,99,3+(i%3),25,i%2?"return":"ink")),
      box(247,56,196,88,"wash edge",5),text(345,86,"241-byte ID","digit"),
      box(261,99,168,33,"paper edge",4),text(345,121,"Wrapped record","note"),
      arrow(115,144,115,208,"reply"),arrow(345,144,345,208),
      left(125,181,"Find","code return"),left(355,181,"Open","code signal"),
      box(37,225,174,68,"paper edge",3),box(29,217,174,68,"paper edge",3),
      box(21,209,174,68,"shade edge",3),text(108,237,"Stored record","label"),text(108,261,"on the key","note"),
      path("M261 226L345 208L429 226V290H261Z","wash edge"),
      text(345,251,"Device state","label"),text(345,276,"still required","note")
    ].join("\n")
  },
  {
    id: "J2", title: "Two different restarts", status: "Board vs host", pair: "F4",
    caption: "One report verified fresh signatures after reboot. Another test found a credential without its ID after a simulated restart. Neither demonstrates both results in the same run.",
    description: "On board X6PKYD, discoverable ES256 and ES384 credentials were named by ID and their fresh signatures verified. The host ES384 simulated-slot test left the list out and checked the returned ID, counter and signature shape, without cryptographic verification of the new assertion.",
    sources: ["scripts/ctap_verify.py · test_ctap2","crates/baosk-env/tests/rram_persistence.rs · ctap2_es384_resident_credential_persists_across_simulated_rram_reboot","lebaosite/design/pinout/features0.gpt63a.md · Evidence ledger"],
    drawing: [
      text(116,37,"Board","head"),text(344,37,"Host test","head"),
      text(116,64,"X6PKYD","code"),text(344,64,"Simulated RRAM","code"),
      ...[["Restart","SoC reboot","New instance"],["Request","IDs supplied","No ID list"],["Checked","Signatures","ID + counter + shape"]].map(([title,a,b],i)=>
        group(0,i*76,path("M18 92H164M296 92H442","rule")+text(230,98,title,"code")+
          box(15,107,202,38,"wash",4)+text(116,132,a)+box(243,107,202,38,"shade",4)+text(344,132,b)))
    ].join("\n")
  },
  {
    id: "J3", title: "The PIN can leave a job open", status: "OpenSK token state", pair: "D3",
    caption: "At this point the PIN exchange has verified the user. It has not set the token’s presence flag. An assertion can still require a fresh action. These are internal flags, not a finished assertion.",
    description: "The PIN path starts a token with user_is_present set to false. The token records user_verified as true and user_present as false. Checking a PIN and recognizing a touch are separate operations.",
    sources: ["OpenSK 46a7593d · libraries/opensk/src/ctap/client_pin.rs · begin_using_pin_uv_auth_token","OpenSK 46a7593d · libraries/opensk/src/ctap/token_state.rs:115–117","lebaosite/pinout/sign-in.md · What the PIN changes"],
    drawing: [
      text(230,36,"After the PIN exchange","head"),
      box(25,61,410,178,"paper edge",10),left(45,91,"Token state","label"),right(415,91,"OpenSK","code"),
      path("M26 108H434M26 173H434","rule"),
      ...["user_verified","user_present"].map((flag,i)=>group(0,65*i,
        left(44,147,flag,"digit")+box(301,121,116,39,i?"wash edge":"shade edge",19)+
        dot(i?322:396,140,12,i?"signal":"return")+text(i?373:346,146,i?"false":"true","code"))),
      path("M322 226V273H300","request"),arrow(304,273,283,273),right(267,280,"Touch can still be due","label")
    ].join("\n")
  },
  {
    id: "J4", title: "Two conversations", status: "Illustrated request", pair: "D4",
    caption: "A site calls WebAuthn in the browser. The browser and OS turn that request into a command for the authenticator. The site never has to assemble a USB packet.",
    description: "Site asks the browser to create or use a credential. On a USB security key these WebAuthn calls can lead to CTAP MakeCredential or GetAssertion commands from the client. The client mediates both paths; only the request direction is shown.",
    sources: ["blog/wave0/ctap0.gpt63a.mdx · Who’s asking?","blog/wave0/using-a-key0.gpt63a.mdx · The first time, you introduce the key"],
    drawing: [
      box(16,15,428,42,"paper edge",4),text(230,43,"Website","label"),
      arrow(99,57,99,130),arrow(361,57,361,130),
      left(20,99,"create()","code"),right(430,99,"get()","code"),text(230,100,"WebAuthn","label signal"),
      box(16,131,428,50,"wash edge",4),text(230,163,"Browser + operating system","label"),
      arrow(99,181,99,216,"reply"),arrow(361,181,361,216,"reply"),
      text(230,211,"CTAP","label return"),text(99,239,"MakeCredential","code"),text(361,239,"GetAssertion","code"),
      box(16,254,428,43,"shade edge",4),text(230,282,"USB security key","label")
    ].join("\n")
  }
]
