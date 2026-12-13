import { SignalWatcher } from "@lit-labs/signals"
import { LitElement, adoptStyles, css, html, nothing } from "lit"
import type { CSSResult, PropertyValues, TemplateResult } from "lit"
import { guard } from "lit/directives/guard.js"
import { ifDefined } from "lit/directives/if-defined.js"
import { keyed } from "lit/directives/keyed.js"
import { repeat } from "lit/directives/repeat.js"
import { signalObject } from "signal-utils/object"
import { controls } from "./style.ts"

export { css, html, svg } from "lit"

type Action<B> = { label: string; to: B; say?: string }
type Prediction = { prompt: string; options: readonly string[]; locked?: boolean }

export type Scene<B extends string> = {
  title: string
  start: B
  beats: Record<B, {
    caption: string | ((guess?: string) => string)
    previous?: B
    actions: readonly Action<B>[]
    prediction?: Prediction
  }>
  draw(view: { beat: B; from?: B; guess?: string }): TemplateResult
  still: CSSResult
  motion?: CSSResult
}

type Snapshot<B> = { beat: B; from?: B; guess?: string; say?: string; turn: number }

/**
 * One reader-driven illustration with a persistent stage and live caption.
 *
 * @cssprop --paper - Ground shared by illustration and controls.
 * @cssprop --ink - Foreground on the paper ground.
 * @cssprop --accent - Contrasting color for emphasis and focus.
 * @cssprop --travel - Duration for a short prop transition (260ms).
 * @cssprop --ease - Easing for prop transitions (ease-out).
 */
class PostScene<B extends string> extends SignalWatcher(LitElement) {
  /** Author-supplied artwork, beats and edges, installed once by mount(). */
  readonly scene?: Scene<B>
  /** The current beat, last transition, optional guess and caption turn. */
  readonly story

  constructor(scene?: Scene<B>) {
    super()
    this.scene = scene
    this.story = scene && signalObject<{ snapshot: Snapshot<B> }>({
      snapshot: { beat: scene.start, turn: 0 },
    })
  }

  protected createRenderRoot() {
    const root = super.createRenderRoot()
    if (this.scene) {
      const { still, motion } = this.scene
      const styles = [controls, still]
      if (motion) styles.push(css`@media (prefers-reduced-motion: no-preference) { ${motion} }`)
      adoptStyles(this.shadowRoot!, styles)
    }
    return root
  }

  advance(to: B, say?: string) {
    const story = this.story!
    const current = story.snapshot
    story.snapshot = {
      ...current,
      beat: to,
      from: to === current.beat ? current.from : current.beat,
      say,
      turn: current.turn + 1,
    }
  }

  replay() {
    const story = this.story!
    story.snapshot = { beat: this.scene!.start, turn: story.snapshot.turn + 1 }
  }

  recordGuess(event: Event) {
    const story = this.story!
    const input = event.target as HTMLInputElement
    story.snapshot = { ...story.snapshot, guess: input.value }
  }

  protected update(changed: PropertyValues) {
    const focused = this.shadowRoot?.activeElement
    super.update(changed)
    if (!focused) return
    if (focused.isConnected && !focused.matches(":disabled")) {
      if (this.shadowRoot?.activeElement !== focused) (focused as HTMLElement).focus()
      return
    }
    const next = this.renderRoot.querySelector<HTMLButtonElement>(".actions button:enabled")
      ?? this.renderRoot.querySelector<HTMLButtonElement>("#previous:enabled, #replay")
    next?.focus()
  }

  protected render() {
    if (!this.scene || !this.story) return nothing
    const { title, beats, draw } = this.scene
    const { beat, from, guess, say, turn } = this.story.snapshot
    const { caption, previous, actions, prediction } = beats[beat]
    return html`
      <main aria-labelledby="scene-title">
        <h1 id="scene-title">${title}</h1>
        <div class="stage" aria-hidden="true" inert data-beat=${beat} data-from=${ifDefined(from)}>
          ${draw({ beat, from, guess })}
        </div>
        <p class="caption" role="status" aria-atomic="true">
          ${guard([turn], () => keyed(turn, html`<span>${say
            ?? (typeof caption === "function" ? caption(guess) : caption)}</span>`))}
        </p>
        ${prediction ? this.renderPrediction(prediction, guess) : nothing}
        ${actions.length ? html`<div class="actions">
          ${repeat(actions, action => action.label, action => html`
            <button type="button" @click=${() => this.advance(action.to, action.say)}>
              ${action.label}
            </button>
          `)}
        </div>` : nothing}
        <div class="navigation">
          <button type="button" id="previous" ?disabled=${previous === undefined}
            @click=${() => previous !== undefined && this.advance(previous)}>Previous</button>
          <button type="button" id="replay" @click=${this.replay}>Replay</button>
        </div>
      </main>
    `
  }

  renderPrediction(prediction: Prediction, guess?: string) {
    return html`
      <fieldset ?disabled=${prediction.locked}>
        <legend>${prediction.prompt} <span class="prediction-state">
          <span>(optional)</span><span>(locked)</span>
        </span></legend>
        <div class="options">
          ${repeat(prediction.options, option => option, (option, index) => html`
            <label for=${`guess-${index}`}>
              <input type="radio" name="prediction" id=${`guess-${index}`}
                .value=${option} .checked=${guess === option}
                @change=${prediction.locked ? nothing : this.recordGuess} />
              ${option}
            </label>
          `)}
        </div>
      </fieldset>
    `
  }
}

customElements.define("post-scene", PostScene)

/** Mount the sole scene in this picture's document. */
export function mount<B extends string>(scene: Scene<B>): void {
  if (document.querySelector("post-scene")) throw new Error("Only one scene may mount per picture")
  if (!scene.title.trim()) throw new Error("A scene needs a title")
  const requireBeat = (target: B) => {
    if (!Object.hasOwn(scene.beats, target)) throw new Error(`Unknown beat: ${target}`)
  }
  requireBeat(scene.start)
  for (const [name, beat] of Object.entries<Scene<B>["beats"][B]>(scene.beats)) {
    if (beat.previous !== undefined) requireBeat(beat.previous)
    for (const action of beat.actions) requireBeat(action.to)
    const labels = beat.actions.map(action => action.label)
    if (new Set(labels).size !== labels.length || labels.some(label => !label.trim())) {
      throw new Error(`${name}: action labels must be nonempty and unique`)
    }
    const { prompt, options } = beat.prediction ?? { prompt: "", options: undefined }
    if (options && (!prompt.trim() || !options.length || new Set(options).size !== options.length
      || options.some(option => !option.trim()))) {
      throw new Error(`${name}: prediction needs a prompt and unique, nonempty options`)
    }
  }
  document.title = scene.title
  document.body.append(new PostScene(scene))
}
