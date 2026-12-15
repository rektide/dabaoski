import { mountStage, upright, type Assets, type Prop, type Scene, type Stage } from './scene.ts'
import { LinearMipmapLinearFilter } from 'three/src/constants.js'
import type { Mesh, MeshStandardMaterial } from 'three'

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
const titles = { room: 'the room', floor: 'the giant rug', mini: 'the mini rug' }
const labels = { key: 'Skeleton key', lock: 'Padlock' }
const reduced = matchMedia('(prefers-reduced-motion: reduce)')
const params = new URLSearchParams(location.search)
const renderer = params.get('renderer')
let scene: Scene = 'room'
let prop: Prop = params.get('prop') === 'lock' ? 'lock' : 'key'
let live: Stage | undefined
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
let onFailure: (reason: unknown) => void

// Hold each subject, then ease through the dissolve in either direction.
// In miniature, put the full turn in the hold: both faces meet front-on.
const hold = 5
const fade = 3
const half = hold + fade
function pose() {
  const phase = time % half
  const t = Math.max(0, (phase - hold) / fade)
  const progress = .5 - .5 * Math.cos(Math.PI * t)
  mix = time < half ? progress : 1 - progress
  if (scene === 'mini') {
    const turn = Math.min(1, phase / hold)
    const eased = turn - .84 * Math.sin(2 * Math.PI * turn) / (2 * Math.PI)
    angle = .3 + eased * (2 * Math.PI - .6) + .6 * t
  } else {
    angle = -.52 * Math.cos(Math.PI * (time + 1.5) / half)
  }
}

function paint() {
  const split = 7 * Math.sin(mix * Math.PI)
  const float = .85 * Math.sin(time * Math.PI / 2)
  hardware.style.opacity = String(1 - mix)
  board.style.opacity = String(mix)
  hardware.style.transform = `translate(${-split}cqh, ${float}cqh)`
  board.style.transform = `translate(${split}cqh, ${float}cqh)`
  slider.valueAsNumber = 100 * mix
  slider.style.setProperty('--mix', `${100 * mix}%`)
  slider.setAttribute('aria-valuetext', `${100 - Math.round(100 * mix)}% ${labels[prop]}, ${Math.round(100 * mix)}% Dabao`)
  try {
    live?.draw({ scene, prop, angle: angle + spinAngle, orbit, mix, aspect, height: stage.clientHeight })
  } catch (error) {
    onFailure(error)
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
    else time = (time + step) % (2 * half)
    pose()
    if (mix === destination) playback(false)
  }
  paint()
  schedule()
}

function schedule() {
  if (playing && !document.hidden) frame ||= requestAnimationFrame(tick)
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
  for (const item of settings) item.setAttribute('aria-pressed', String(item.dataset.scene === scene))
  for (const item of props) item.setAttribute('aria-pressed', String(item.dataset.prop === prop))
  stage.dataset.scene = scene
  stage.dataset.prop = prop
  stage.setAttribute('aria-label', `${labels[prop]} and Dabao • ${titles[scene]}`)
  byId('start').textContent = labels[prop]
  restart(playing)
}

function route() {
  const name = location.hash.slice(1)
  scene = name === 'floor' || name === 'mini' ? name : 'room'
  if (location.protocol !== 'file:') prop = new URLSearchParams(location.search).get('prop') === 'lock' ? 'lock' : 'key'
  select()
}
for (const item of settings) item.onclick = () => {
  if (scene !== item.dataset.scene) location.hash = item.dataset.scene!
}
for (const item of props) item.onclick = () => {
  prop = item.dataset.prop as Prop
  const url = new URL(location.href)
  url.searchParams.set('prop', prop)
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
  time = value === 0 ? 0 : fadeTime(value)
  orbit = spinAngle = 0
  pose()
  paint()
}
slider.oninput = () => seek(slider.valueAsNumber / 100)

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
  stage.classList.toggle('live', active)
  stage.tabIndex = active ? 0 : -1
  spin.hidden = byId('hint').hidden = !active
  for (const item of settings) {
    if (item.dataset.scene === 'room') continue
    const size = item.dataset.scene === 'mini' ? 'Mini' : 'Giant'
    item.querySelector('small')!.textContent = `${size}${active ? ' 3D' : ''} rug`
  }
  engine.textContent = name
}

async function load(path: string) {
  const response = await fetch(`../../${path}.glb`)
  if (!response.ok) throw new Error(`${path}: HTTP ${response.status}`)
  return response.arrayBuffer()
}

async function open(assets: Assets, gpu: boolean) {
  let closed = false
  let timer: ReturnType<typeof setTimeout>
  const failed = (error: unknown) => {
    if (closed) return
    closed = true
    clearTimeout(timer)
    console.warn(gpu ? 'Switching to WebGL 2:' : 'Switching to cutouts:', error)
    queueMicrotask(() => {
      live?.dispose()
      live = undefined
      if (spinning) playback(false, false)
      show(gpu ? 'Opening WebGL 2…' : 'Cutouts · 3D unavailable', false)
      if (gpu) void open(assets, false)
    })
  }
  onFailure = failed
  const ready = () => {
    if (closed) return
    clearTimeout(timer)
    show(gpu ? 'Use.GPU' : 'WebGL 2', true)
  }
  timer = setTimeout(() => failed('No first frame'), 15000)
  try {
    let next: Stage
    if (gpu) {
      const { start } = await import('./gpu.js')
      next = await start(assets, ready, failed)
    } else {
      const { createStage } = await import('../webgl.js')
      next = await mountStage(async (canvas, models) => {
        const layer = await createStage(canvas, models, failed)
        const board = layer.models.board
        if (board) {
          board.matrixAutoUpdate = false
          board.matrix.fromArray(upright)
        }
        layer.models.carpet?.traverse(node => {
          const material = (node as Mesh).material as MeshStandardMaterial
          if (!material?.map) return
          material.map.generateMipmaps = true
          material.map.minFilter = LinearMipmapLinearFilter
          material.map.anisotropy = 4
          material.map.needsUpdate = true
        })
        return {
          dispose: layer.dispose,
          draw(model, camera) {
            for (const [name, group] of Object.entries(layer.models)) group.visible = name === model
            layer.draw(camera)
          },
        }
      }, assets)
    }
    if (closed) return next.dispose()
    live = next
    paint()
    if (!gpu) ready()
  } catch (error) {
    failed(error)
  }
}

async function boot() {
  route()
  if (location.protocol === 'file:' || renderer === 'stills') return show('Cutouts', false)
  show('Opening 3D…', false)
  const [key, lock, board, carpet] = await Promise.all([
    load('hardware/skeleton-key'), load('hardware/padlock'), load('dabao/branded'), load('carpet/carpet'),
  ])
  await open({ key, lock, board, carpet }, !!navigator.gpu && renderer !== 'webgl')
}
boot().catch(error => {
  console.warn('Could not load models:', error)
  show('Cutouts · models unavailable', false)
})
