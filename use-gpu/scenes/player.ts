import { hasRug, type Prop, type Scene } from './scene.ts'
import { createLayers } from './layers.ts'

const byId = (id: string) => document.getElementById(id)!
const stage = byId('stage')
const engine = byId('engine')
const toggle = byId('toggle')
const spin = byId('spinOnly')
const slider = byId('fade') as HTMLInputElement
const hardware = byId('hardware')
const board = byId('board')
const settings = document.querySelectorAll<HTMLButtonElement>('#settings button')
const props = document.querySelectorAll<HTMLButtonElement>('#props button')
const cues = document.querySelectorAll<HTMLButtonElement>('#cues button')
const titles = { cycle: 'full cycle', room: 'the room', floor: 'the giant rug', mini: 'the mini rug' }
const labels = { key: 'Skeleton key', lock: 'Padlock' }
const reduced = matchMedia('(prefers-reduced-motion: reduce)')
const params = new URLSearchParams(location.search)
const layers = createLayers(params.get('renderer'), paint)
let scene: Scene = 'room'
let selected: Prop = params.get('prop') === 'lock' ? 'lock' : 'key'
let prop = selected
let live = false
let ready = false
let playing = !reduced.matches
let spinning = false
let destination: 0 | 1 | null = null
let orbit = 0
let spinAngle = 0
let mix = 0
let angle = 0
let time = 0
let last = 0
let frame = 0
let aspect = 1
let progress = 0

// Hold each subject, then ease through the dissolve in either direction.
// In miniature, put the full turn in the hold: both faces meet front-on.
const hold = 5
const fade = 3
const half = hold + fade
function pose() {
  const phase = time % half
  const t = Math.max(0, (phase - hold) / fade)
  const dissolve = .5 - .5 * Math.cos(Math.PI * t)
  const leg = Math.floor(time / half)
  mix = leg % 2 === 0 ? dissolve : 1 - dissolve
  // Change hardware only under a fully opaque board. Four legs, one key hold.
  prop = scene !== 'cycle' ? selected : leg === 1 || leg === 2 ? 'lock' : 'key'
  progress = scene === 'cycle' ? (leg + dissolve) / 4 : mix
  if (scene === 'mini') {
    const turn = Math.min(1, phase / hold)
    const eased = turn - .84 * Math.sin(2 * Math.PI * turn) / (2 * Math.PI)
    angle = .3 + eased * (2 * Math.PI - .6) + .6 * t
  } else {
    angle = -.52 * Math.cos(Math.PI * (time + 1.5) / half)
  }
}

function paint() {
  const result = layers.present({ scene, prop, angle: angle + spinAngle, orbit, mix, aspect, height: stage.clientHeight })
  if (ready !== result.ready) {
    ready = result.ready
    schedule()
  }
  if (result.unavailable && playing) playback(false, false)
  if (engine.textContent !== result.status || live !== result.live) show(result.status, result.live)
  // Keep the last complete composition while a seek or a slow download resolves.
  if (!ready) return
  if (stage.dataset.scene !== scene) stage.dataset.scene = scene
  if (stage.dataset.prop !== prop) stage.dataset.prop = prop
  // Warm one leg ahead, once its predecessor has actually been on screen.
  if (playing && !spinning && time >= 1) {
    layers.request('board', true)
    if (scene === 'cycle' && time >= half) layers.request('lock', true)
  }
  const split = 7 * Math.sin(mix * Math.PI)
  const float = .85 * Math.sin(time * Math.PI / 2)
  hardware.style.opacity = String(1 - mix)
  board.style.opacity = String(mix)
  hardware.style.transform = `translate(${-split}cqh, ${float}cqh)`
  board.style.transform = `translate(${split}cqh, ${float}cqh)`
  slider.valueAsNumber = 100 * progress
  slider.style.setProperty('--mix', `${100 * progress}%`)
  slider.setAttribute('aria-valuetext', `${100 - Math.round(100 * mix)}% ${labels[prop]}, ${Math.round(100 * mix)}% Dabao`)
  if (scene === 'cycle') {
    const current = Math.round(progress * 4)
    if (cues[current].ariaCurrent !== 'true') cues.forEach((cue, i) => cue.setAttribute('aria-current', String(current === i)))
  }
}

function tick(now: number) {
  frame = 0
  const step = last ? Math.min(.15, (now - last) / 1000) : 0
  last = now
  if (spinning) spinAngle += step * .78
  else {
    // Ease out the residual yaw when rejoining the loop from a manual cue.
    spinAngle *= Math.exp(-3 * step)
    if (destination === 0) time = Math.max(hold, time - step)
    else if (destination === 1) time = Math.min(half, time + step)
    else time = (time + step) % ((scene === 'cycle' ? 4 : 2) * half)
    pose()
    if (mix === destination) playback(false)
  }
  paint()
  schedule()
}

function schedule() {
  if (playing && ready && !document.hidden) frame ||= requestAnimationFrame(tick)
  else {
    cancelAnimationFrame(frame)
    frame = last = 0
  }
}

function playback(play: boolean, spinOnly = spinning) {
  if (spinning && !spinOnly) spinAngle = Math.atan2(Math.sin(spinAngle), Math.cos(spinAngle))
  playing = play
  spinning = spinOnly
  destination = null
  const label = playing ? 'Pause' : 'Play'
  toggle.title = label
  toggle.setAttribute('aria-label', label)
  toggle.querySelector('use')!.setAttribute('href', `#${label.toLowerCase()}`)
  spin.setAttribute('aria-pressed', String(spinning))
  schedule()
}

function restart(play: boolean) {
  time = orbit = spinAngle = 0
  pose()
  playback(play, false)
  paint()
}

function select() {
  const cycle = scene === 'cycle'
  for (const item of settings) item.setAttribute('aria-pressed', String(item.dataset.scene === scene))
  for (const item of props) item.setAttribute('aria-pressed', String(item.dataset.prop === selected))
  byId('props').hidden = byId('start').hidden = byId('end').hidden = cycle
  byId('cues').hidden = !cycle
  byId('mixer').classList.toggle('cycle', cycle)
  slider.setAttribute('aria-label', cycle ? 'Key, Dabao, padlock, Dabao, key' : 'Dissolve to Dabao')
  stage.setAttribute('aria-label', cycle ? 'Skeleton key, Dabao and padlock in the sunset room' : `${labels[selected]} and Dabao • ${titles[scene]}`)
  byId('start').textContent = labels[selected]
  restart(playing)
}

function route() {
  const name = location.hash.slice(1)
  scene = name === 'floor' || name === 'mini' || name === 'cycle' ? name : 'room'
  if (location.protocol !== 'file:') selected = new URLSearchParams(location.search).get('prop') === 'lock' ? 'lock' : 'key'
  select()
}
for (const item of settings) item.onclick = () => {
  if (scene !== item.dataset.scene) location.hash = item.dataset.scene!
}
for (const item of props) item.onclick = () => {
  selected = item.dataset.prop as Prop
  const url = new URL(location.href)
  url.searchParams.set('prop', selected)
  if (location.protocol !== 'file:') history.replaceState(null, '', url)
  select()
}
window.addEventListener('hashchange', route)
document.addEventListener('visibilitychange', schedule)
reduced.addEventListener('change', () => { if (reduced.matches) playback(false) })
toggle.onclick = () => playback(!playing)
byId('replay').onclick = () => restart(true)
spin.onclick = () => playback(true, !spinning)

// Invert the easing curve so Play continues from exactly the selected mix.
const fadeTime = (value: number) => hold + fade * Math.acos(1 - 2 * value) / Math.PI
function seek(value: number) {
  playback(false, false)
  const position = scene === 'cycle' ? value * 4 : value
  const leg = Math.floor(position)
  time = leg * half + (position === leg ? 0 : fadeTime(position - leg))
  orbit = spinAngle = 0
  pose()
  paint()
}
slider.oninput = () => seek(slider.valueAsNumber / 100)
cues.forEach((cue, i) => { cue.onclick = () => seek(i / 4) })

// The end labels cue a one-way fade. Clicking the other label mid-flight
// reverses the same arc without a cut; scrubbing still gives instant poses.
function cue(value: 0 | 1) {
  if (reduced.matches || value === mix) return seek(value)
  playback(true, false)
  destination = value
  const yaw = angle + spinAngle
  time = fadeTime(mix)
  pose()
  spinAngle = Math.atan2(Math.sin(yaw - angle), Math.cos(yaw - angle))
}
byId('start').onclick = () => cue(0)
byId('end').onclick = () => cue(1)

let pointer: { id: number, x: number } | undefined
stage.onpointerdown = event => {
  if (!live || pointer || event.button !== 0) return
  stage.setPointerCapture(event.pointerId)
  pointer = { id: event.pointerId, x: event.clientX }
}
stage.onlostpointercapture = () => { pointer = undefined }
stage.onpointermove = event => {
  if (pointer?.id !== event.pointerId) return
  playback(false)
  orbit += (event.clientX - pointer.x) * Math.PI * 1.5 / Math.min(stage.clientWidth, stage.clientHeight)
  pointer.x = event.clientX
  paint()
}
stage.onkeydown = event => {
  if (!live || event.altKey || event.ctrlKey || event.metaKey) return
  if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight' && event.key !== 'Home') return
  event.preventDefault()
  playback(false)
  if (event.key === 'Home') orbit = spinAngle = 0
  else orbit += event.key === 'ArrowLeft' ? -.18 : .18
  paint()
}
new ResizeObserver(() => {
  aspect = stage.clientWidth / stage.clientHeight
  paint()
}).observe(stage)

function show(name: string, active: boolean) {
  live = active
  if (!live && spinning) playback(false, false)
  stage.classList.toggle('live', active)
  stage.tabIndex = active ? 0 : -1
  spin.hidden = byId('hint').hidden = !active
  for (const item of settings) {
    if (!hasRug(item.dataset.scene as Scene)) continue
    const size = item.dataset.scene === 'mini' ? 'Mini' : 'Giant'
    item.querySelector('small')!.textContent = `${size}${active ? ' 3D' : ''} rug`
  }
  engine.textContent = name
}

route()
