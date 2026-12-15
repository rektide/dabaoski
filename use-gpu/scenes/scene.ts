import type { Orbit as StageOrbit } from '../webgl.ts'

export type Orbit = StageOrbit & { target: number[] }
export type Scene = 'room' | 'floor' | 'mini'
export type Prop = 'key' | 'lock'
export type Model = Prop | 'board' | 'carpet'
export type Assets = Record<Model, ArrayBuffer>
export type Shot = { scene: Scene, prop: Prop, angle: number, orbit: number, mix: number, aspect: number, height: number }
export type Layer = {
  draw: (model: Model, camera: Orbit) => void
  dispose: () => void
}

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
// camera dimensions by that factor. All three canvases are equally tall.
export function camera(model: Model, { scene, angle, orbit, aspect }: Shot): Orbit {
  const mini = scene === 'mini'
  const carpet = model === 'carpet'
  const pitch = mini ? .33 : scene === 'floor' ? .245 : .115
  const span = Math.max(mini ? .082 : .076, (mini ? .079 : .044) / aspect)
  const distance = .17
  const scale = carpet && !mini ? Math.max(3.85, 1.95 * aspect) : 1
  const center = model === 'key' ? .031 : .029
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

export type Stage = { draw: (shot: Shot) => void, dispose: () => void }
export type Mount = (canvas: HTMLCanvasElement, assets: Partial<Assets>) => Promise<Layer>

export async function mountStage(mount: Mount, assets: Assets): Promise<Stage> {
  const layers: Layer[] = []
  const canvases: HTMLCanvasElement[] = []
  const dispose = () => {
    for (const layer of layers) layer.dispose()
    for (const canvas of canvases) canvas.remove()
  }
  const attach = async (id: string, models: Partial<Assets>) => {
    const canvas = document.createElement('canvas')
    document.getElementById(id)!.append(canvas)
    canvases.push(canvas)
    const layer = await mount(canvas, models)
    layers.push(layer)
    return layer
  }
  try {
    const hardware = await attach('hardware', { key: assets.key, lock: assets.lock })
    const board = await attach('board', { board: assets.board })
    const carpet = await attach('carpet', { carpet: assets.carpet })
    let previous: Shot | undefined
    function draw(shot: Shot) {
      const { scene, prop, mix, orbit, aspect, angle } = shot
      const frame = scene !== previous?.scene || aspect !== previous.aspect || shot.height !== previous.height
      const turned = orbit !== previous?.orbit || angle !== previous.angle
      if (frame || (scene !== 'room' && orbit !== previous?.orbit)) carpet.draw('carpet', camera('carpet', shot))
      if (frame || prop !== previous?.prop || (mix < 1 && (turned || previous?.mix === 1))) {
        hardware.draw(prop, camera(prop, shot))
      }
      if (frame || (mix > 0 && (turned || !previous?.mix))) board.draw('board', camera('board', shot))
      previous = shot
    }
    return { draw, dispose }
  } catch (error) {
    dispose()
    throw error
  }
}
