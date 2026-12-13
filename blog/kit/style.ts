import { css } from "lit"

export const controls = css`
  :host {
    --paper: #faf6ec;
    --ink: #282521;
    --accent: #345a4e;
    --travel: 260ms;
    --ease: ease-out;
    --rule: #d9d1c1;
    --edge: #746858;
    display: block;
    color: var(--ink);
    color-scheme: light;
    font: 1rem / 1.5 system-ui, sans-serif;
    overflow-wrap: anywhere;
  }

  *, *::before, *::after { box-sizing: border-box; }

  main {
    max-inline-size: 48rem;
    margin-inline: auto;
    padding: clamp(.625rem, 2.5vw, 1.25rem);
    background: var(--paper);
    border: 1px solid var(--rule);
    border-radius: .875rem;
  }

  h1 {
    position: absolute;
    inline-size: 1px;
    block-size: 1px;
    clip-path: inset(50%);
    overflow: hidden;
    white-space: nowrap;
  }

  .stage {
    min-inline-size: 0;
    padding: clamp(.625rem, 2.5vw, 1rem);
    border: 1px solid var(--rule);
    border-radius: .5rem;
    background: #f2eadc;
  }

  .caption {
    min-block-size: 3lh;
    margin: .875rem 0 0;
    padding-inline-start: .75rem;
    border-inline-start: 3px solid var(--accent);
    font-weight: 550;
  }

  .actions, .navigation, .options {
    display: flex;
    flex-wrap: wrap;
    gap: .625rem;
  }

  .actions {
    min-block-size: 44px;
    align-items: start;
    margin-block: .75rem 1rem;
  }

  .navigation {
    padding-block-start: .75rem;
    border-block-start: 1px solid var(--rule);
  }

  button, label {
    min-inline-size: 44px;
    min-block-size: 44px;
    padding: .375em .875em;
    border: 1px solid var(--edge);
    border-radius: .375rem;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  button {
    background: #fffaf0;
    box-shadow: inset 0 -2px var(--rule);
  }

  .actions button {
    border-color: var(--accent);
    background: #e7efe5;
    box-shadow: inset 0 -2px #becec0;
    font-weight: 650;
  }

  @media (hover: hover) {
    button:hover:enabled, label:hover { background: #dce9db; }
  }

  button:active:enabled {
    background: #d1e0d0;
    box-shadow: inset 0 2px #b7c8ba;
  }

  button:disabled {
    background: transparent;
    border-color: var(--rule);
    color: #6a6258;
    cursor: default;
    box-shadow: none;
  }

  button:focus-visible, label:has(input:focus-visible) {
    outline: 3px solid var(--accent);
    outline-offset: 2px;
  }

  fieldset {
    min-inline-size: 0;
    margin: .75rem 0 0;
    padding: 0;
    border: 0;
  }

  legend {
    max-inline-size: 100%;
    margin-block-end: .375rem;
    padding: 0;
    font-weight: 650;
  }

  legend span { font-weight: 400; }

  label {
    display: flex;
    align-items: center;
    gap: .5em;
    background: #fffaf0;
  }

  label:has(input:checked) { background: #e7efe5; }

  input[type="radio"] {
    flex: none;
    inline-size: 1em;
    block-size: 1em;
    margin: 0;
    accent-color: var(--accent);
  }

  @media (forced-colors: active) {
    :host {
      --rule: GrayText;
      --edge: ButtonText;
      --accent: Highlight;
    }
  }
`
