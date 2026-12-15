import { LinearMipmapLinearFilter } from 'three/src/constants.js'
import type { Mesh, MeshStandardMaterial } from 'three'
import { camera, hasRug, upright, type Layer, type Model, type Renderer, type Shot } from './scene.ts'

const paths = { key: 'hardware/skeleton-key', lock: 'hardware/padlock', board: 'dabao/branded', carpet: 'carpet/carpet' }
type Backend = 'Use.GPU' | 'WebGL 2'
type Subject = {
  host: HTMLElement
  still: boolean
  stillFailed?: boolean
  data?: ArrayBuffer
  missing?: boolean
  live?: boolean
  canvas?: HTMLCanvasElement
  layer?: Layer
  timer?: number
  last?: Shot
}

async function webgl(failed: (error: unknown) => void): Promise<Renderer> {
  const { createStage } = await import('../webgl.js')
  return {
    dispose() {},
    async mount(canvas, model, data, ready) {
      const layer = await createStage(canvas, { [model]: data }, failed)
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
      let first = true
      return {
        dispose: layer.dispose,
        draw(view) {
          layer.draw(view)
          if (first) ready()
          first = false
        },
      }
    },
  }
}

// One cache entry per subject, from the first request through renderer changes.
// A slow GLB never holds up its cutout, another layer, or the controls.
export function createLayers(preference: string | null, refresh: () => void) {
  const flat = location.protocol === 'file:' || preference === 'stills'
  let backend: Backend | undefined = flat ? undefined : navigator.gpu && preference !== 'webgl' ? 'Use.GPU' : 'WebGL 2'
  let renderer: Renderer | undefined
  let shot: Shot
  const subjects = new Map<Model, Subject>()

  function fail(which: Backend, error: unknown) {
    if (backend !== which) return
    console.warn(`${which} unavailable:`, error)
    backend = which === 'Use.GPU' ? 'WebGL 2' : undefined
    for (const subject of subjects.values()) {
      clearTimeout(subject.timer)
      subject.host.classList.remove('rendered')
      subject.canvas?.remove()
      subject.layer?.dispose()
      subject.canvas = subject.layer = subject.last = undefined
      subject.live = false
    }
    renderer?.dispose()
    renderer = undefined
    if (backend) void open(backend)
    refresh()
  }

  async function open(which: Backend) {
    const failed = (error: unknown) => queueMicrotask(() => fail(which, error))
    const timer = setTimeout(() => failed('No device'), 15000)
    try {
      // Chromium can expose navigator.gpu without an adapter. In that case
      // skip the entire Use.GPU bundle, not just the device creation.
      let next: Renderer
      if (which === 'Use.GPU') {
        const adapter = await navigator.gpu.requestAdapter({ powerPreference: 'high-performance' })
        if (!adapter) throw new Error('No WebGPU adapter')
        if (backend !== which) return
        next = await (await import('./gpu.js')).start(adapter, failed)
      } else next = await webgl(failed)
      if (backend !== which) return next.dispose()
      renderer = next
      for (const [model, subject] of subjects) void attach(model, subject)
    } catch (error) {
      failed(error)
    } finally {
      clearTimeout(timer)
    }
  }

  async function attach(model: Model, subject: Subject) {
    if (!renderer || !backend || !subject.data || subject.canvas) return
    const which = backend
    const canvas = subject.canvas = document.createElement('canvas')
    subject.host.append(canvas)
    subject.timer = window.setTimeout(() => fail(which, `No first frame: ${model}`), 15000)
    const ready = () => {
      if (subject.canvas !== canvas) return
      clearTimeout(subject.timer)
      subject.live = true
      subject.host.classList.add('rendered')
      queueMicrotask(refresh)
    }
    try {
      const layer = await renderer.mount(canvas, model, subject.data, ready)
      if (subject.canvas !== canvas) return layer.dispose()
      subject.layer = layer
      layer.draw(camera(model, shot))
      subject.last = shot
    } catch (error) {
      fail(which, error)
    }
  }

  async function load(model: Model, subject: Subject) {
    try {
      const response = await fetch(`../../${paths[model]}.glb`)
      if (!response.ok) throw new Error(`${model}: HTTP ${response.status}`)
      subject.data = await response.arrayBuffer()
    } catch (error) {
      console.warn(`Using ${model} cutout:`, error)
      subject.missing = true
      return refresh()
    }
    await attach(model, subject)
  }

  function request(model: Model, ahead = false): Subject {
    const cached = subjects.get(model)
    if (cached) return cached
    const host = document.querySelector<HTMLElement>(`[data-model="${model}"]`)!
    const subject: Subject = { host, still: false }
    subjects.set(model, subject)
    const image = host.querySelector('img')!
    image.fetchPriority = ahead ? 'low' : 'high'
    image.src = image.dataset.src!
    image.decode().then(() => {
      subject.still = true
      refresh()
    }, error => {
      console.warn(`Missing ${model} cutout:`, error)
      subject.stillFailed = true
      refresh()
    })
    if (backend) void load(model, subject)
    return subject
  }

  function draw(model: Model, subject: Subject) {
    const { layer, last } = subject
    if (!layer || !backend) return
    if (last && shot.scene === last.scene && shot.aspect === last.aspect && shot.height === last.height
      && shot.orbit === last.orbit && (model === 'carpet' || shot.angle === last.angle)) return
    try {
      layer.draw(camera(model, shot))
      subject.last = shot
    } catch (error) {
      fail(backend, error)
    }
  }

  if (backend) void open(backend)
  return {
    request,
    present(next: Shot) {
      shot = next
      const visible: Model[] = []
      if (shot.mix < 1) visible.push(shot.prop)
      if (shot.mix > 0) visible.push('board')
      const layers = visible.map(model => request(model))
      if (hasRug(shot.scene)) draw('carpet', request('carpet'))
      const ready = layers.every(layer => layer.still || layer.live)
      if (ready) visible.forEach((model, index) => draw(model, layers[index]))
      const live = ready && layers.some(layer => layer.live)
      const unavailable = layers.some(layer => layer.stillFailed && (!backend || layer.missing))
      const status = unavailable ? 'Artwork unavailable · choose another subject'
        : !ready ? 'Waiting for artwork…' : live ? backend!
        : flat ? 'Cutouts' : !backend || layers.some(layer => layer.missing) ? 'Cutouts · 3D unavailable' : 'Opening 3D…'
      return { ready, live, status, unavailable }
    },
  }
}
