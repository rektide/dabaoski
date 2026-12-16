import type { Orbit as StageOrbit } from '../webgl.ts'

export type Orbit = StageOrbit & { target: number[] }
export type Scene = 'cycle' | 'room' | 'floor' | 'mini'
export type Prop = 'key' | 'lock'
export type Model = Prop | 'board' | 'carpet'
export type Shot = { scene: Scene, prop: Prop, angle: number, orbit: number, mix: number, aspect: number, height: number }
export type Layer = {
  draw: (camera: Orbit, matrix?: Float32Array) => void
  dispose: () => void
}
export type Mount = (canvas: HTMLCanvasElement, model: Model, data: ArrayBuffer, ready: () => void) => Promise<Layer>
export type Renderer = { mount: Mount, dispose: () => void }

// Column-major parent transform in metres. USB-C up (−X → +Y), components
// facing the audience (+Y → +Z), with the PCB midplane on the spin axis.
export const upright = new Float32Array([
  0, -1, 0, 0,
  0, 0, 1, 0,
  -1, 0, 0, 0,
  0, 0, -.0008, 1,
])

// Orbit each subject about its own vertical, keeping the same focal plane,
// camera height and lens. Scaling the rug is equivalent to dividing its
// camera dimensions by that factor. All canvases are equally tall.
export function camera(model: Model, { scene, angle, orbit, aspect }: Shot): Orbit {
  const mini = scene === 'mini'
  const carpet = model === 'carpet'
  const pitch = mini ? .33 : scene === 'floor' ? .245 : .115
  const span = Math.max(mini ? .082 : .076, (mini ? .079 : .044) / aspect)
  const distance = .17
  const scale = carpet && !mini ? Math.max(3.85, 1.95 * aspect) : 1
  const center = model === 'key' || model === 'lock' ? .031 : .029
  return {
    radius: distance / scale,
    near: .012 / scale,
    far: .45,
    target: [0, (mini ? .024 : .023) / scale - (carpet ? 0 : center), 0],
    fov: 2 * Math.atan(span / (2 * distance)),
    pitch,
    bearing: carpet ? (mini ? .27 : .085) + .22 * Math.sin(orbit) : angle + orbit,
  }
}

export const hasRug = (scene: Scene) => scene === 'floor' || scene === 'mini'
