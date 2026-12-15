import React, { provide, render, unmount, useOne, useResource, useState, yeet } from '@use-gpu/live'
import { Queue, QueueReconciler, Suspense } from '@use-gpu/frame'
import { GLTFData, GLTFNode, type GLTF } from '@use-gpu/gltf'
import { Canvas, getGPUAdapter, mountGPUDevice } from '@use-gpu/webgpu'
import { tonemapACES } from '@use-gpu/wgsl/tonemap/aces.wgsl'
import { DeviceContext, DirectionalLight, Environment, ImageTexture, OrbitCamera, Pass, RawFullScreen, RenderTarget } from '@use-gpu/workbench'
import { mountStage, upright, type Assets, type Model, type Mount, type Orbit } from './scene.ts'

type View = { model: Model, camera: Orbit, width: number, height: number }

// The GLB's linear sampler has no mip levels. Rebind the same embedded JPEG
// through Use.GPU's anisotropic ImageTexture to keep distant knots from
// sparkling. The BIN payload follows the JSON chunk and an 8-byte header.
function Rug({ data, gltf }: { data: ArrayBuffer, gltf: GLTF }) {
  const url = useResource(dispose => {
    const image = gltf.images![0]
    const view = gltf.bufferViews![image.bufferView!]
    const offset = 28 + new DataView(data).getUint32(12, true) + (view.byteOffset ?? 0)
    const bytes = new Uint8Array(data, offset, view.byteLength)
    const url = URL.createObjectURL(new Blob([bytes], { type: image.mimeType }))
    dispose(() => URL.revokeObjectURL(url))
    return url
  }, [data])
  return <ImageTexture url={url} render={map => {
    const model = map ? { ...gltf, bound: { ...gltf.bound!, texture: [map] } } : gltf
    return <GLTFNode gltf={model} node={0} />
  }} />
}

export async function start(assets: Assets, ready: () => void, failed: (error: unknown) => void) {
  const adapter = await getGPUAdapter()
  const { device } = await mountGPUDevice(adapter, { required: [], optional: [], limits: {} })
  let active = true
  const onError = (event: GPUUncapturedErrorEvent) => failed(event.error)
  device.addEventListener('uncapturederror', onError)
  device.lost.then(reason => { if (active) failed(reason) })
  const release = () => {
    active = false
    device.removeEventListener('uncapturederror', onError)
    device.destroy()
  }

  // Independent dispatch queues on one device: an idle rug costs no draws
  // while the hardware spins. Reveal the triptych only after all first frames.
  let pending = 3
  const mount: Mount = async (canvas, models) => {
    let painted = false
    const firstFrame = () => {
      if (painted) return
      painted = true
      if (!--pending) ready()
    }
    let update: (next: View) => void
    function Lens() {
      const [view, set] = useState<View | null>(null)
      update = set
      const subject = useOne(() => view && (
        <GLTFData data={models[view.model]} render={gltf => models.carpet
          ? <Rug data={models.carpet} gltf={gltf} />
          : <GLTFNode gltf={gltf} node={0} matrix={models.board ? upright : undefined} />
        } />
      ), view?.model)
      if (!view) return null
      const { width, height, camera } = view
      return (
        <Canvas canvas={canvas} width={width} height={height} backgroundColor={[0, 0, 0, 0]}>
          <Suspense>
            <RenderTarget colorSpace="linear" format="rgba16float" samples={4}
              then={texture => (
                <Pass mode="fullscreen">
                  <RawFullScreen texture={texture} filter={tonemapACES} />
                </Pass>
              )}>
              <OrbitCamera {...camera}>
                <Pass lights>
                  <DirectionalLight position={[-3, 5, 4]} color={[1, .85, .64]} intensity={2.15} />
                  <DirectionalLight position={[3, 2, -4]} color={[1, .88, .72]} intensity={3.2} />
                  <DirectionalLight position={[2, 1, 5]} color={[.76, .88, 1]} intensity={.78} />
                  <Environment preset="pisa" gain={1.08}>
                    {subject}
                  </Environment>
                </Pass>
              </OrbitCamera>
            </RenderTarget>
            {QueueReconciler.quote(yeet(firstFrame))}
          </Suspense>
        </Canvas>
      )
    }
    const root = render(provide(DeviceContext, device, <Queue><Lens /></Queue>))
    return {
      draw(model, camera) {
        const ratio = Math.min(1.5, devicePixelRatio, 1250 / canvas.clientHeight, 2400 / canvas.clientWidth)
        const width = Math.round(canvas.clientWidth * ratio)
        const height = Math.round(canvas.clientHeight * ratio)
        if (canvas.width !== width) canvas.width = width
        if (canvas.height !== height) canvas.height = height
        update({ camera, model, width, height })
      },
      dispose() { unmount(root) },
    }
  }
  try {
    const stage = await mountStage(mount, assets)
    return { draw: stage.draw, dispose() { stage.dispose(); release() } }
  } catch (error) {
    release()
    throw error
  }
}
