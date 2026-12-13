import { css, svg } from "../scene.ts"

// A small tile of fibres, shared by the coloured stock and the paper cutouts.
export const stock = (id: string) => svg`
  <pattern id=${id} width="53" height="41" patternUnits="userSpaceOnUse">
    <path fill="none" stroke="#291c25" opacity=".13" stroke-width=".75"
      d="M4 6l3 -1m8 6h1m20 8l2 -1M3 26l2 1m10 10h2m14 -32h1m-8 16l2 -1m18 14l3 1M8 17h1m40 -11h2M30 32l1 1"/>
    <path fill="none" stroke="#fffadc" opacity=".29" stroke-width=".8"
      d="M8 10l2 -1m7 18h4m15 -15l1 1m8 10l1 -1M5 34h2m12 -31h1m10 13l1 -1m9 13l2 -1M49 39h2M9 22h1"/>
  </pattern>`

export const print = css`
  .stage {
    padding: 0;
    overflow: hidden;
    border: none;
    color: #1d3437;
  }
  .stage svg {
    display: block;
    width: 100%;
    fill: currentColor;
    font: bold 16px Georgia, "Times New Roman", serif;
  }
  .small {
    font: 700 12px Arial, sans-serif;
    letter-spacing: 1.5px;
  }
  .cut { filter: drop-shadow(1px 3px 1px #291b2340); }
`
