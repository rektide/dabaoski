import { css, html, mount, svg } from "../scene.ts"

type Beat = "ready" | "open" | "shown"

mount<Beat>({
  title: "A folded card",
  start: "ready",
  beats: {
    ready: {
      caption: "The folded card is on the table. The bronze pin marks the upper corner.",
      prediction: { prompt: "What shape is inside?", options: ["Circle", "Square"] },
      actions: [{ label: "Look at the card", to: "open" }],
    },
    open: {
      caption: "The fold is shut. The pin is still in place.",
      previous: "ready",
      actions: [
        { label: "Keep looking", to: "open", say: "The fold stays shut." },
        { label: "Lift the fold", to: "shown" },
      ],
    },
    shown: {
      caption: guess => `Inside the fold: a square.${guess ? ` Your guess was ${guess}.` : ""}`,
      previous: "open",
      actions: [{ label: "Set the fold down", to: "open", say: "The fold is down. The pin stayed put." }],
    },
  },
  draw: () => html`
    <svg class="card" viewBox="0 0 280 156">
      ${svg`
        <title>${'Fixture markup: "quotes", {braces}, &#10; and </ScRiPt> café'}</title>
        <path d="M42 22h192l9 12v109H42z" fill="#cbb79b" />
        <path d="M38 17h192l9 12v109H38z" fill="#fff8e5" stroke="#746858" />
        <path d="M72 48h134v64H72z" fill="#e6d5b8" stroke="#a28c70" />
        <path d="M124 65h30v30h-30z" fill="#345a4e" />
        <path class="fold" d="M70 47h138v61l-11 6H70z" fill="#eeddbd" stroke="#746858" />
        <circle class="pin" cx="52" cy="32" r="7" fill="#884d31" />
      `}
    </svg>
  `,
  still: css`
    .stage .card { display: block; width: min(100%, 25rem); margin-inline: auto; }
    .stage .fold { transform-box: fill-box; transform-origin: top; }
    .stage[data-beat="shown"] .fold { transform: scaleY(.18); }
  `,
  motion: css`
    .stage .fold { transition: transform var(--travel) var(--ease); }
  `,
})
