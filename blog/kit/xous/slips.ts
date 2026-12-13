import { css, html, mount, svg } from "../scene.ts"
import { print, stock } from "./print.ts"

type Beat = "ready" | "waiting" | "open" | "touched"

const pencil = svg`
  <g transform="translate(164 37)">
    <g class="pencil cut">
      <path d="M0 0L19 -6H104Q108 -6 108 -2V2Q108 6 104 6H19Z" fill="#ffdda7" stroke="#553b31"/>
      <path d="M0 0L7 -2V2Z"/>
      <path d="M19 -6H88V6H19L22 2L19 0L22 -3Z" fill="#eda02d"/>
      <path d="M19 -6H88V-2H22ZM22 2H88V6H19Z" fill="#ffdb70"/>
      <path d="M22 3H88V6H19Z" fill="#ba5727"/>
      <rect x="87" y="-6" width="12" height="12" fill="#54736e"/>
      <path d="M90 -5V5M95 -5V5" stroke="#bad3bb" stroke-width="2"/>
      <path d="M99 -6H104Q108 -6 108 -2V2Q108 6 104 6H99Z" fill="#da6550"/>
    </g>
  </g>`

const stub = svg`
  <g class="stub">
    <g class="cut" transform="rotate(-5 66 93)">
      <path fill="#ffc65f" stroke="#824922" stroke-width=".8"
        d="M25 52H106V86a7 7 0 0 0 0 14V130l-6 -3 -5 4 -8 -3 -6 3 -7 -4 -5 3 -8 -2 -5 3 -5 -4 -5 3 -7 -2 -7 3 -7 -4V100a7 7 0 0 0 0 -14Z"/>
      <path d="M31 58H100M32 118H99" stroke="#974923" stroke-dasharray="2 3" stroke-width="2"/>
      <ellipse cx="65" cy="88" rx="24" ry="23" stroke="#a85e32" stroke-width="1.5" fill="#ffe0a2"/>
      <ellipse cx="65" cy="88" rx="9.5" ry="15" stroke="currentColor" fill="none" stroke-width="5"/>
      <circle cx="65" cy="88" r="2.5"/>
      <path d="M25 52H106V130H25Z" fill="url(#fibre)"/>
    </g>
  </g>`

const news = svg`
  <g class="news">
    <g transform="rotate(3 206 94)" class="cut">
      <path fill="#aa4233" d="M134 77L202 44Q206 42 210 44L278 77V130H134Z"/>
      <g class="fold">
        <path fill="#fff5d6" d="M141 59H259L271 71V120H141Z"/>
        <path fill="#e2bc87" d="M259 59V72H271Z"/>
        <text x="206" y="84" font-size="19" text-anchor="middle" font-style="italic">Confirmed</text>
      </g>
      <path fill="#ec845a" d="M134 85L207 114L278 85V130H134Z"/>
      <path fill="#d15b42" d="M134 130L199 100Q206 96 213 100L278 130Z"/>
      <path d="M134 129L199 99Q206 95 213 99L278 129" stroke="#ffb281" fill="none"/>
      <path fill="url(#fibre)" d="M134 85L207 114L278 85V130H134Z"/>
    </g>
  </g>`

const ledger = svg`
  <g transform="rotate(-3 100 99)" class="cut">
    <rect x="14" y="48" width="162" height="106" rx="6" fill="#273a49"/>
    <path d="M23 50H169V148H23Z" fill="#ceaf87"/>
    <path d="M23 47H169V145H23Z" fill="#fff6d9"/>
    <path d="M25 72H169M25 98H169M25 124H169" stroke="#a3bec1"/>
    <path d="M40 47V145" stroke="#dc8d76"/>
    ${[58, 76, 94, 112, 130].map(y => svg`
      <circle cx="30" cy=${y} r="3.4" />
      <path d=${`M12 ${y}q0 -7 8 -6t10 6`} stroke="#a46836" stroke-width="4" fill="none"/>
      <path d=${`M12 ${y}q0 -7 8 -6t10 6`} stroke="#ffd488" stroke-width="2" fill="none"/>`)}
    <text class="small" x="49" y="65">CHECK</text>
    <text class="idle" x="49" y="92" font-size="19" fill="#71655a" font-style="italic">None open</text>
    <text class="opened" x="49" y="92" font-size="20">Open</text>
    <text class="ink" x="49" y="119" font-size="20" fill="#913e2a" font-style="italic">Confirmed</text>
    <path d="M23 47H169V145H23Z" fill="url(#grain)"/>
  </g>`

const key = svg`
  <g transform="translate(236 122)">
    <ellipse cx="2" cy="6" rx="45" ry="27" fill="#523322" opacity=".27"/>
    <path d="M-44 -2V4a44 25 0 0 0 88 0V-2Z" fill="#283338"/>
    <ellipse cy="-2" rx="44" ry="25" fill="#424d4e"/>
    <ellipse cy="-2" rx="36" ry="20" fill="#132d32"/>
    <g class="switch">
      <path d="M-32 -13V-2a32 16 0 0 0 64 0V-13Z" fill="#ac4028"/>
      <ellipse cy="-13" rx="32" ry="16" fill="#f07649"/>
      <ellipse cy="-13" rx="23" ry="11" fill="none" stroke="#ffbc79" stroke-width="2"/>
    </g>
    <ellipse class="shade" cy="-17" rx="18" ry="8" fill="#4e2c2a"/>
  </g>
  <clipPath id="edge"><rect width="300" height="170"/></clipPath>
  <g clip-path="url(#edge)"><g class="finger">
    <path id="hand" d="M310 -50L314 45L300 46Q295 62 278 58L255 52L247 73Q241 88 227 82Q217 77 222 64L240 14Q242 9 252 5L265 -1L275 -50Z"/>
    <use href="#hand" fill="#592f29" opacity=".24" transform="translate(5 7)"/>
    <use href="#hand" fill="#93513d" stroke="#612f2a" stroke-width="1.3"/>
    <path d="M240 14L223 64Q218 79 231 82Q226 77 228 68L245 17Q248 12 258 8L270 2L276 -18H266L263 -2L251 4Z" fill="#bb7050"/>
    <path d="M227 71Q225 68 231 57Q238 54 245 62L241 73Q232 80 227 71Z" fill="#ebae85"/>
    <path d="M255 52L262 32M270 55L276 39M288 58L292 45M238 44l10 4" stroke="#612f2a" stroke-width="1.5" fill="none"/>
    <use href="#hand" fill="url(#grain)"/>
    <path d="M249 -29L318 -8V22L246 -1Z" fill="#264d52"/>
    <path d="M249 -9L318 12" stroke="#e7ce81" stroke-width="3"/>
  </g></g>`

// A routing diagram fits below the desks when they face each other.
const routes = svg`
  <path d="M50 12V107M550 12V107" stroke="#577373" fill="none" stroke-dasharray="1 3"/>
  ${["Request", "Reply", "News"].map((label, index) => svg`
    <g class="track" transform="translate(0 ${24 + index * 35})">
      <path d="M50 0H207M393 0H550" stroke="#8eaaa3" stroke-dasharray="4 6"/>
      <text x="300" y="5" text-anchor="middle" fill="#bed2c8" font-size="17" font-style="italic">${label}</text>
    </g>`)}
  <g>
  ${["Begin check", svg`Reply · <tspan font-family="Arial, sans-serif">0</tspan>`, "News · Confirmed"].map((label, index) => svg`
    <g class="route" transform="translate(0 ${24 + index * 35})">
      <g transform=${index ? "translate(600 0) scale(-1 1)" : ""}>
        <path d="M50 0H207M393 0H550" stroke="currentColor" stroke-width="1.7"/>
        <circle cx="50" r="4"/>
        <path d="M535 -6L551 0L535 6L538 0Z"/>
      </g>
      <text x="300" y="5" text-anchor="middle" font-size="17">${label}</text>
    </g>`)}
  </g>`

mount<Beat>({
  title: "Two slips inside the key",
  start: "ready",
  beats: {
    ready: {
      caption: "Sign-in is listening. No check is open. Your finger hovers above the key.",
      actions: [{ label: "Begin check", to: "waiting" }],
    },
    waiting: {
      caption: "Begin check sent. The calling thread has put down its pencil to wait for a reply.",
      previous: "ready",
      actions: [{ label: "Take reply", to: "open" }],
    },
    open: {
      caption: "Sign-in has a receipt: 0. The check is open. No touch yet.",
      previous: "waiting",
      actions: [
        { label: "Keep hovering", to: "open", say: "Still just the receipt. No result." },
        { label: "Touch the key", to: "touched" },
      ],
    },
    touched: {
      caption: "Two slips at Sign-in: the reply 0 and a separate message, Confirmed.",
      previous: "open",
      actions: [{ label: "Wind back the touch", to: "open", say: "Replaying without the press. The reply 0 stays put." }],
    },
  },
  draw: () => html`
    <svg class="sign" viewBox="0 0 300 170">
      <defs>${stock("fibre")}</defs>
      <rect width="300" height="170" fill="url(#fibre)"/>
      <text x="18" y="32" font-size="25">Sign-in</text>
      ${pencil}
      <g stroke="#527768" stroke-width="1.4" fill="#a9c8ad" stroke-dasharray="4 4">
        <rect x="18" y="48" width="95" height="86" rx="6"/>
        <rect x="130" y="48" width="152" height="86" rx="6"/>
      </g>
      <g text-anchor="middle" class="small">
        <text x="66" y="156">REPLY</text>
        <text x="206" y="156">NEWS</text>
      </g>
      ${stub}${news}
    </svg>
    <div class="seam"><i></i><span>Xous</span><i></i></div>
    <svg class="presence" viewBox="0 0 300 170">
      <defs>${stock("grain")}</defs>
      <rect width="300" height="170" fill="url(#grain)"/>
      <text x="18" y="32" font-size="25">Presence</text>
      ${ledger}${key}
      <g class="request">
        <g class="cut" transform="rotate(5 96 97)">
          <path d="M11 74H178L170 97L178 119H11Z" fill="#324d60"/>
          <path d="M17 80V113" stroke="#f5c379" stroke-width="3"/>
          <text x="30" y="103" font-size="21" fill="#fff7d9">Begin check</text>
        </g>
      </g>
    </svg>
    <svg class="routes" viewBox="0 0 600 118">${routes}</svg>`,
  still: css`
    ${print}
    .stage {
      display: grid;
      justify-content: center;
      grid-template-columns: min(100%, 360px);
      background: #1d3437;
      --across: 0px;
      --down: 158px;
    }
    .stage svg { overflow: visible; }
    .stage .routes { display: none; }
    .sign { background: #c0d9bb; }
    .presence { background: #efd3a3; }
    .seam {
      display: flex;
      align-items: center;
      justify-content: space-evenly;
      height: 28px;
      color: #ffeabc;
      font: bold 14px Georgia, serif;
      letter-spacing: 2px;
      text-transform: uppercase;
    }
    .seam i {
      background: #0e1e22;
      box-shadow: 0 1px #74857a, inset 0 2px #071417;
      border-radius: 3px;
      width: 22%;
      height: 6px;
    }
    .pencil { transform: rotate(-16deg); }
    [data-beat="waiting"] .pencil { transform: translateY(-9px); }
    .stub, .news, .request, .opened, .ink { opacity: 0; }
    .stub, .news { transform: translate(var(--across), var(--down)) scale(.7); }
    .request { transform: translate(calc(-1 * var(--across)), calc(-1 * var(--down))) scale(.7); }
    .fold { transform-origin: 206px 108px; transform: scaleY(.03); }
    [data-beat="waiting"] .request,
    :is([data-beat="open"], [data-beat="touched"]) :is(.stub, .opened),
    [data-beat="touched"] :is(.news, .ink, .fold) { opacity: 1; transform: none; }
    .stage:not([data-beat="ready"]) .idle { opacity: 0; }
    .shade { opacity: .21; }
    [data-beat="touched"] .shade { opacity: .45; }
    [data-beat="touched"] .finger { transform: translateY(31px); }
    [data-beat="touched"] .switch { transform: translateY(7px); }
    @media (min-width: 600px) {
      .stage {
        grid-template-columns: 1fr 32px 1fr;
        --across: 260px;
        --down: 0px;
      }
      .seam { flex-direction: column; height: auto; }
      .seam i { width: 6px; height: 22%; }
      .seam span { writing-mode: vertical-rl; }
      .stage .routes { display: block; grid-column: 1 / -1; }
      .route { color: #bed2c8; fill: currentColor; }
      [data-beat="ready"] .route,
      [data-beat="waiting"] .route:not(:first-of-type),
      [data-beat="open"] .route:last-of-type { opacity: 0; }
      .stage:not([data-beat="ready"]) .track:first-of-type,
      :is([data-beat="open"], [data-beat="touched"]) .track:nth-of-type(2),
      [data-beat="touched"] .track { opacity: 0; }
      [data-beat="waiting"] .route:first-of-type,
      [data-beat="open"] .route:nth-of-type(2),
      [data-beat="touched"] .route:last-of-type { color: #ffcf79; }
    }
  `,
  motion: css`
    .stage[data-from] :is(.pencil, .finger, .switch, .fold, .stub, .request, .news, .ink, .shade) {
      transition: transform var(--travel) var(--ease), opacity 145ms;
    }
    .stage[data-beat="waiting"] .request, .stage[data-from="waiting"] .stub {
      transition: transform 390ms ease-in-out, opacity 130ms;
    }
    .stage[data-beat="touched"] .switch { transition-delay: 135ms; }
    .stage[data-beat="touched"] .ink { transition-delay: 185ms; }
    .stage[data-beat="touched"] .news { transition-delay: 310ms; }
    .stage[data-beat="touched"] .fold { transition-delay: 480ms; }
    .stage[data-from="touched"] .news { transition-delay: 115ms; }
    .stage[data-from="waiting"] .request { transition: opacity 100ms; }
    .route { transition: opacity var(--travel); }
    .stage[data-beat="touched"] .route:last-of-type { transition-delay: 310ms; }
  `,
})
