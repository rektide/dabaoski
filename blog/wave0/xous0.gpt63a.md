---
type: DesignNote
title: "The reply that beats your finger — private direction and source notes"
description: "Day 2 Xous screenplay: stage the gap between an acknowledgement and a human event, then let a reader discover the extent of a page loan."
resource: /blog/wave0/xous0.gpt63a.md
status: draft
generated:
  by: "model:openai/gpt-6.3-astra"
  at: "2026-12-13"
sources:
  - resource: "opencode://ses_d92b4a057ffeRQxbpffz0jzRK5"
    title: "Independent Day 2 article, two reader-playable scenes and first kit requests"
  - resource: /blog/wave0/xous0.gpt63a.mdx
    title: "Reader copy and complete linear screenplay"
  - resource: "https://github.com/betrusted-io/xous-book/tree/df860d729ce317bd26095e8cd4378021e222b9b5/src"
    title: "Xous authors on architecture, memory, names and push messages"
  - resource: "https://github.com/betrusted-io/xous-core/tree/ce9a96e16c18aaff69a3a17635c177c3e4026df6"
    title: "Code read from the service workspace's Xous revision; file-level references below"
  - resource: /services/baosk-presence-svc/src/main.rs
    title: "Presence service reply, monitor and listener behavior"
  - resource: /services/baosk-ctap-svc/src/main.rs
    title: "Event-driven OpenSK worker and callback server"
  - resource: /crates/baosk-presence/src/lib.rs
    title: "State transitions and simulated input test"
---

# The reply that beats your finger

Private companion to [the unbound Leafbud 5 draft](xous0.gpt63a.mdx). The post itself is the static cut. Its numbers, paired desk captions, choices and reveal are meant to work in the private reader today. Keep the actor names and beats available as text when the embeds arrive.

**Day 2 job:** give someone who has touched a key a way to read “OpenSK meets Xous.” Start with the surprising reply, make a process boundary worth the trouble, then show how ordinary work gets done across it. Stop at the listener. The full port, other services, credential path and end-to-end evidence belong to the integration story. “Sign-in” is a stage name for the process running the OpenSK worker, never the website. The only thing that should look like an approval in this article is a *reported presence outcome*; no login-success checkmark.

## Scene one · Two slips (first build)

**Reader’s discovery:** an unanswered human question can coexist with a completed blocking call. If the reader changes the timing of a touch, only one of the two slips should change. Put this at **The reply that beats your finger**, after the line about deciding when the finger comes down.

Art: a cut-paper theatre, two labelled desk surfaces, a narrow seam marked “Xous” and a little slot on each side. A finger-shaped shadow over a drawn button, kept away from the actual controls. The right desk has a ruled ledger. The left has two distinct positions for *reply* and *news*. Use a torn stub for the first and a folded note for the second, each carrying text. Leave space where the second will go. The empty space is the point.

| Reader action | What changes in the picture | Caption / announcement |
| --- | --- | --- |
| Arrive | Already connected; result slot empty; no light show. | “Sign-in is listening. No check open.” |
| **Begin check** | A narrow request crosses to Presence. Pause the sending thread with a small pencil laid down on Sign-in’s desk. | “Begin check sent. The calling thread is waiting for a reply.” |
| **Take reply** | Open a line at Presence. The stub marked `0` comes back; pencil stands up. Keep shadow aloft. | “Reply received. Check open. No touch yet.” |
| **Keep hovering** | One silent beat. Leave the stub, open line and blank slot exactly as they were. | “Still just the receipt. No result.” |
| **Touch the key** | Shadow dips; write “Confirmed” on the open line, then place a fresh folded “Confirmed” note at the listener. Keep `0` visible. | “Two slips: reply 0 and a separate confirmation.” |
| **Wind back the touch** | Restore the snapshot just after the reply. Shadow lifts; only the new note and ledger result disappear. | “Replaying without the press. Reply 0 remains.” |

“Keep hovering” and “Touch the key” are alternatives after the reply. Hover is a repeatable observation, not a ticking clock. There is no deadline in this short excerpt; no touch is simulated by waiting for the animation. Rewind is a **counterfactual replay**, never a protocol command or an undo of a real press. Replay from the start also clears the receipt. Show delivered news on the illustrated success path only. The nearby queue-full paragraph does the failure case; don’t build a queue simulator. If budget permits only one effect, let the note fold back out of view while the stub stays put.

Static cut: keep beats 1–4 in order, with the two paired lists. “Take the scene either way” works by reading one alternative, then the other; a frozen first frame alone would lose the lesson. The **Who decides when to answer?** timer example is a spoken counterpoint, no third widget.

## Scene two · Two lamps (second priority)

**Reader’s discovery:** a sender’s description of the interesting bytes and the receiver’s actual readable extent differ. At **A page under two lamps**, after the experiment is introduced, draw one fixed cream sheet with a nick in a corner. Keep that nick absolutely still. Write SUN large at its head and MOON small but legible at its foot; bracket SUN with “valid: 3 bytes.” Two labelled cones of light show *access*, not copies. Everything is in view for the audience.

1. **Predict** — Sender lit, Reader dark. Offer **SUN only** or **SUN and MOON**. Selecting either records a guess, never a score or a gate. **Show loan** works without a guess.
2. **Show loan** — leave the page in place. Extinguish Sender, illuminate Reader all the way down. Swap text labels to “Sender: mapping unavailable” and “Reader: whole page, read only.” Put “You predicted …” beside the result if supplied. Say “The reader can read both words. Three bytes is advice.” Don’t hide the answer behind a hover target.
3. **Return page** — switch labels and lamps back. “Reader no longer has this mapping. Sender can read the same page again.” **Replay** resets the prediction. A reader who steps back can inspect the loan without being asked to guess again.

Static cut: the prediction question must precede the paragraph revealing MOON. Preserve the three tableaux, including the returned page. Avoid suggesting a read-only loan permits simultaneous reads through the original sender mapping, that return erases any copies the reader made, or that Presence sends pages in scene one.

## What I need from the kit

- A small inline scene with a stable stage, live caption, named actions at a choice, previous step and replay. Author-supplied pictures should be able to hold one prop fixed across beats, swap labels, and revisit an earlier snapshot. A local optional prediction is enough. No measurements, network, sign-in, device access, autoplay or cross-scene state.
- For the proposed Lit and signals kit, I want to supply the words, named beats, still art and which action leads to which beat. Please provide the common controls, caption announcement, motion preference and sizing behavior. The two tests of fit are **the receipt survives rewind** and **the sheet never moves**. No need for a free-running timeline or physics.
- Small-screen composition first: stack desks with a horizontal seam at phone width; preserve reading order Sign-in, Presence, caption, actions. Keep both slips visible together. Fit a 320 CSS-pixel viewport without horizontal scrolling; wrap controls, allow text zoom, keep targets finger-sized. Give a focused button a predictable successor on step change. No drag, timed press, pointer-only gesture or color-only signal. Keyboard and touch do the same job. With reduced motion, render the next still directly. Announce one concise result per action; don’t read decorative lettering twice.
- Retain a readable linear version in the Leaflet document independent of scripts or embed availability. At integration time verify actual fallback and mobile height in the reader, including denied frame loads. The companion is never required to understand the post.

## Evidence and limits

Local implementation baseline `997e88f873b5a0bf1c07b59f1f0c86ee6bb29aca`; concurrent service edits were present. Checked the relevant reply and queue handling against the parent version as well. Local links below are navigation; identifiers and paths name what was inspected. No device trace, emulator run, hosted Xous run or test execution is claimed.

- [OpenSK environment](../../crates/baosk-env/src/lib.rs), `check_init`, `wait_with_timeout`, `check_complete`; [event-driven service](../../services/baosk-ctap-svc/src/main.rs), `run_opensk_service`, `EventPresenceProvider` and listener loop. The callback is an endpoint in the client process, not an extra process. The worker consumes a local inbox. The drawing compresses that handoff and the internal monitor thread. This is the non-`ctap-bringup` path.
- [Presence client](../../services/baosk-presence-svc/src/lib.rs), `register_listener` and `begin_check`; [wire vocabulary](../../crates/baosk-presence/src/api.rs), `BeginCheck = 0`, `RegisterListener = 4`, `PRESENCE_EVENT_OPCODE`, SID word encoding; [server](../../services/baosk-presence-svc/src/main.rs), `MonitorProxy`, `hardware_monitor_thread`, `notify_listener`, `BeginCheck`. The client discards the start call’s result. The drawn receipt depicts a successful return, not a stored object or proof the monitor armed. The 20 ms sleep is a request, not measured cadence. The example assumes a physical backend reporting a recognized press; other backends exist.
- [State machine and test](../../crates/baosk-presence/src/lib.rs), `on_hardware_event` and `simulated_hardware_event_driven_state_transitions`: ignored while idle, first resolution latched, duplicate suppressed. This concerns events processed in those states. It doesn’t establish physical timing, origin authentication or delivery. The single-connection setting concerns [name-service accounting](https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/services/xous-names/src/main.rs#L172-L197), not proof of the caller’s identity.
- Xous Book: [kernel](https://github.com/betrusted-io/xous-book/blob/df860d729ce317bd26095e8cd4378021e222b9b5/src/ch03-00-introducing-the-kernel.md), [memory](https://github.com/betrusted-io/xous-book/blob/df860d729ce317bd26095e8cd4378021e222b9b5/src/ch03-01-memory-layout.md), [messages](https://github.com/betrusted-io/xous-book/blob/df860d729ce317bd26095e8cd4378021e222b9b5/src/ch07-00-messages.md) and [callback idiom](https://github.com/betrusted-io/xous-book/blob/df860d729ce317bd26095e8cd4378021e222b9b5/src/ch07-05-asynchronous.md). Use the [pinned source](../../services/Cargo.toml) for particulars: [message variants and advisory fields](https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/xous-rs/src/definitions/messages/mod.rs#L18-L165), [kernel delivery](https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/kernel/src/syscall.rs#L85-L205) and [deferred timer reply](https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/services/xous-ticktimer/src/main.rs#L141-L184).
- SUN and MOON are invented. [Bare-metal lending](https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/kernel/src/services.rs#L1495-L1550) special-cases same-process delivery; [RISC-V page size](https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/xous-rs/src/arch/riscv/mem.rs#L16) and [lend/return mappings](https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/kernel/src/arch/riscv/mem.rs#L897-L996) ground the two-process scene. An ordinary host unit test cannot witness these page-table changes.
