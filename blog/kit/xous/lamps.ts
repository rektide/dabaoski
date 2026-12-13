import { css, html, mount, svg } from "../scene.ts"
import { print, stock } from "./print.ts"

type Beat = "predict" | "loan" | "returned"

const prediction = { prompt: "What will the reader see on loan?", options: ["SUN only", "SUN and MOON"] }

const star = (x: number, y: number, size: number) => svg`
  <path transform="translate(${x} ${y}) scale(${size})" d="M0 -7Q.8 -.8 5 0Q.8 .8 0 7Q-.8 .8 -5 0Q-.8 -.8 0 -7Z"/>`

// Mirror the entire light rig, not the paper or the type.
const pendant = (owner: "sender" | "reader") => svg`
  <g class=${owner} transform=${owner === "reader" ? "translate(340 0) scale(-1 1)" : ""}>
    <path d="M39 -2V16Q39 22 44 28" stroke="#0b1d27" stroke-width="7" fill="none"/>
    <path d="M38 -2V16Q38 22 43 28" stroke="#779595" stroke-width="2" fill="none"/>
    <g class="light">
      <path d="M38 80L95 43L334 289H81Z" fill="url(#beam)"/>
      <path d="M45 82L105 284M86 56L305 284" stroke="#fff69f" stroke-width="2" opacity=".36"/>
      <circle cx="69" cy="63" r="51" fill="url(#bloom)"/>
    </g>
    <g transform="translate(66 62) rotate(-34)" class="cut">
      <rect x="-11" y="-44" width="22" height="25" rx="6" fill="#bb753e"/>
      <path d="M-10 -39H10M-10 -34H10" stroke="#ffc671" stroke-width="2"/>
      <path d="M-36 0Q-31 -32 0 -33Q31 -32 36 0Z" fill="#cd563b"/>
      <path d="M-33 -1Q-29 -24 -6 -31Q-18 -25 -16 -1Z" fill="#ee8960"/>
      <path d="M30 -2Q26 -24 8 -31Q30 -26 36 -2Z" fill="#943e33"/>
      <ellipse rx="37" ry="9" fill="#722e2b" stroke="#ffac65" stroke-width="2"/>
      <circle cy="1" r="11" fill="#887665"/>
      <g class="light">
        <ellipse rx="35" ry="8" fill="#ffbd51"/>
        <circle cy="1" r="12" fill="#fffdda"/>
        <path d="M-20 11l-5 6M-11 16l-3 9M0 18v10M11 16l3 9M20 11l5 6"
          stroke="#fff6b2" stroke-width="2.5" stroke-linecap="round"/>
      </g>
    </g>
  </g>`

const page = svg`
  <g class="sheet cut">
    <path id="leaf" d="M104 93L217 92L236 110L235 232L225 237L235 240V249L105 251Z"/>
    <use href="#leaf" fill="#a98c61" transform="translate(1 4)"/>
    <use href="#leaf" fill="#fff1c9" stroke="#ffe5a2"/>
    <path d="M217 92L236 110L216 109Z" fill="#d79b4c"/>
    <path d="M105 173H235M105 191H235M105 209H235M105 227H235" stroke="#d5ba83" stroke-width=".9"/>
    <g transform="translate(132 123)">
      ${Array.from({ length: 12 }, (_, n) => svg`
        <path transform="rotate(${n * 30})" d="M-1 -12L0 -18L1 -12Z" fill="#bb512c"/>`)}
      <circle r="10" fill="#e47932"/>
    </g>
    <text x="154" y="132" font-size="26">SUN</text>
    <path d="M153 135V140H215V135M184 140V146" stroke="#984129" stroke-width="1.6" fill="none"/>
    <text x="170" y="161" text-anchor="middle" font-family="Arial, sans-serif" font-size="14" fill="#8b3928">valid: 3 bytes</text>
    <path d="M139 216a13 13 0 1 0 12 19Q133 237 139 216Z" fill="#294561"/>
    <g fill="#294561">${star(145, 222, .7)}${star(150, 215, .4)}</g>
    <text x="158" y="235" font-size="18">MOON</text>
    <use href="#leaf" fill="url(#fleck)"/>
  </g>`

mount<Beat>({
  title: "A page under two lamps",
  start: "predict",
  beats: {
    predict: {
      caption: "Only the sender can read the page. It marks SUN as valid. MOON is at the foot.",
      prediction,
      actions: [{ label: "Show loan", to: "loan" }],
    },
    loan: {
      caption: "The whole page: SUN and MOON, read only. The sender loses access. “Valid” is advice.",
      prediction: { ...prediction, locked: true },
      previous: "predict",
      actions: [{ label: "Return page", to: "returned" }],
    },
    returned: {
      caption: "The reader’s mapping is gone. The sender can read the same page again.",
      previous: "loan",
      actions: [],
    },
  },
  draw: ({ beat }) => html`
    <svg viewBox="0 0 340 276">
      <defs>
        ${stock("fleck")}
        <linearGradient id="beam" x2=".3" y2="1">
          <stop stop-color="#ffd66e" stop-opacity=".95"/>
          <stop offset="1" stop-color="#ffca66" stop-opacity=".36"/>
        </linearGradient>
        <radialGradient id="bloom">
          <stop stop-color="#fff4b2"/>
          <stop offset="1" stop-color="#ffca66" stop-opacity="0"/>
        </radialGradient>
        <linearGradient id="night" x2="0" y2="1">
          <stop stop-color="#132534"/>
          <stop offset="1" stop-color="#294857"/>
        </linearGradient>
      </defs>
      <rect x="-200" width="740" height="276" fill="url(#night)"/>
      <g fill="#fed388">
        ${star(136, 36, 1)}${star(179, 50, .6)}${star(201, 27, .55)}
        ${star(23, 110, .65)}${star(312, 96, .8)}${star(70, 227, .95)}
        ${star(42, 205, .45)}${star(284, 211, .8)}${star(307, 233, .55)}
        ${star(-55, 76, .7)}${star(-22, 193, .5)}${star(-85, 165, .9)}
        ${star(411, 90, .5)}${star(367, 149, .8)}${star(430, 207, .85)}
      </g>
      <path d="M-200 200Q-122 269 0 236Q83 217 174 242Q276 267 340 238T540 215V276H-200Z" fill="#142d3a"/>
      <rect x="-200" width="740" height="276" fill="url(#fleck)"/>
      ${pendant("sender")}${pendant("reader")}
      ${page}
      <g text-anchor="middle" fill="#fff1cc" font-size="20">
        <path d="M5 119H97V169L84 178H5ZM243 119H335V178H256L243 169Z" fill="#132534"/>
        <path d="M14 123H88M252 123H326" stroke="#9a8054" stroke-width="1.4"/>
        <text x="51" y="143">Sender</text>
        <text x="289" y="143">Reader</text>
        <g fill="#ffdc94" font-family="Arial, sans-serif" font-size="14">
          <text x="51" y="165">${beat === "loan" ? "No access" : "Can read"}</text>
          <text x="289" y="165">${beat === "loan" ? "Read only" : "No access"}</text>
        </g>
      </g>
    </svg>`,
  still: css`
    ${print}
    .stage { background: #132534; }
    .stage svg { max-width: 425px; margin-inline: auto; overflow: visible; }
    .light { opacity: 0; }
    [data-beat="loan"] .reader .light, .stage:not([data-beat="loan"]) .sender .light { opacity: 1; }
  `,
  motion: css`
    .stage .light { transition: opacity 115ms ease-in; }
    [data-beat="loan"] .reader .light, .stage:not([data-beat="loan"]) .sender .light {
      transition: opacity var(--travel) var(--ease) 130ms;
    }
  `,
})
