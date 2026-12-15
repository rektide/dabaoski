import {
  ACESFilmicToneMapping, DirectionalLight, Group, HemisphereLight, Mesh,
  PerspectiveCamera, PMREMGenerator, Scene, WebGLRenderer, type Object3D,
} from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js'
import { bindCamera, overview, projection } from './camera.ts'

export type Orbit = {
  radius: number, fov: number, bearing: number, pitch: number, target: ArrayLike<number>,
  near?: number, far?: number,
}

// Keep the glTF hierarchy intact. Use one wrapper per asset for scene placement
// so the original CAD-to-glTF transform and the model's physical units survive.
export async function createStage(
  canvas: HTMLCanvasElement,
  assets: Record<string, ArrayBuffer>,
  failed: (error: unknown) => void,
) {
  const context = canvas.getContext('webgl2', { alpha: true, antialias: true })
  if (!context) throw new Error('WebGL 2 is unavailable')
  const loader = new GLTFLoader()
  const models: Record<string, Group> = {}
  const scene = new Scene()
  await Promise.all(Object.entries(assets).map(async ([key, data]) => {
    const { scene: gltf } = await loader.parseAsync(data, '')
    const group = models[key] = new Group()
    group.add(gltf)
    scene.add(group)
  }))

  if (context.isContextLost()) throw new Error('WebGL context lost during model load')
  const renderer = new WebGLRenderer({ canvas, context, alpha: true, antialias: true })
  const lost = () => failed(new Error('WebGL context lost'))
  canvas.addEventListener('webglcontextlost', lost)
  renderer.toneMapping = ACESFilmicToneMapping
  const studio = new RoomEnvironment()
  const pmrem = new PMREMGenerator(renderer)
  const lightMap = pmrem.fromScene(studio, .04, .1, 100, { size: 64 })
  scene.environment = lightMap.texture
  scene.environmentIntensity = .78
  studio.dispose()
  pmrem.dispose()
  const key = new DirectionalLight(0xffebcb, 2.15)
  key.position.set(-.026, .052, -.021)
  const fill = new DirectionalLight(0xbfd4ff, 1.15)
  fill.position.set(4, 3, 6)
  scene.add(key, fill, new HemisphereLight(0xfff7ed, 0x796854, .4))
  const camera = new PerspectiveCamera()
  let width = 0, height = 0
  function draw({ bearing, pitch, target, radius, fov, near = .001, far = 1 }: Orbit) {
    if (!canvas.clientWidth || !canvas.clientHeight) return
    if (canvas.clientWidth !== width || canvas.clientHeight !== height) {
      width = canvas.clientWidth
      height = canvas.clientHeight
      renderer.setPixelRatio(Math.min(1.5, window.devicePixelRatio))
      renderer.setSize(width, height, false)
    }
    camera.aspect = width / height
    camera.near = near
    camera.far = far
    camera.fov = fov * 180 / Math.PI
    camera.updateProjectionMatrix()
    camera.rotation.set(-pitch, -bearing, 0, 'YXZ')
    camera.position.set(0, 0, radius).applyQuaternion(camera.quaternion)
    camera.position.x += target[0]
    camera.position.y += target[1]
    camera.position.z += target[2]
    renderer.render(scene, camera)
  }

  function dispose() {
    canvas.removeEventListener('webglcontextlost', lost)
    scene.traverse(mesh => {
      if (!(mesh instanceof Mesh)) return
      mesh.geometry.dispose()
      for (const material of [mesh.material].flat()) {
        material.map?.dispose()
        material.dispose()
      }
    })
    lightMap.dispose()
    renderer.dispose()
  }
  return { models, draw, dispose }
}

export async function start(canvas: HTMLCanvasElement, data: ArrayBuffer, failed: (reason: unknown) => void) {
  const stage = await createStage(canvas, { board: data }, failed)
  const ink = document.querySelector<HTMLInputElement>('#ink')!
  // GLTFLoader sanitizes the node name for animation paths, retaining the original in userData.
  let legend: Object3D | undefined
  stage.models.board.traverse(node => {
    if (node.userData.name === 'Baochip silkscreen:1') legend = node
  })
  let home = overview(canvas.clientWidth / canvas.clientHeight)
  let view = home
  let frame = 0
  const draw = () => {
    frame = 0
    if (legend) legend.visible = ink.checked
    stage.draw(projection(view, canvas.clientWidth / canvas.clientHeight))
  }
  try {
    draw()
  } catch (error) {
    stage.dispose()
    throw error
  }
  const schedule = () => { frame ||= requestAnimationFrame(draw) }
  const bind = () => bindCamera(canvas, home, view, next => { view = next; schedule() })
  let unbind = bind()
  const observer = new ResizeObserver(() => {
    const next = overview(canvas.clientWidth / canvas.clientHeight)
    if (next !== home) {
      unbind()
      home = view = next
      unbind = bind()
    }
    schedule()
  })
  observer.observe(canvas)
  ink.addEventListener('change', schedule)
  return () => {
    observer.disconnect()
    unbind()
    ink.removeEventListener('change', schedule)
    cancelAnimationFrame(frame)
    stage.dispose()
  }
}
