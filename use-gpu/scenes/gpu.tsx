import React, { provide, render, unmount, useOne, useResource, useState, yeet } from '@use-gpu/live'
import { Queue, QueueReconciler, Suspense } from '@use-gpu/frame'
import { GLTFData, GLTFNode, type GLTF } from '@use-gpu/gltf'
import { Canvas, mountGPUDevice } from '@use-gpu/webgpu'
import { tonemapACES } from '@use-gpu/wgsl/tonemap/aces.wgsl'
import { DeviceContext, DirectionalLight, Environment, ImageTexture, MatrixContext, OrbitCamera, Pass, RawFullScreen, RenderTarget } from '@use-gpu/workbench'
import { upright, type Mount, type Orbit } from './scene.ts'

type View = { camera: Orbit, width: number, height: number, matrix?: Float32Array }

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

export async function start(adapter: GPUAdapter, failed: (error: unknown) => void, studio: 'sunset' | 'afterglow' = 'sunset') {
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

  // Each subject joins the device independently and replaces its own poster.
  const mount: Mount = async (canvas, model, data, ready) => {
    let painted = false
    const firstFrame = () => {
      if (painted) return
      painted = true
      // The queue quote follows the ACES pass. Keep the still on top until
      // the GPU has actually finished the transparent frame.
      device.queue.onSubmittedWorkDone().then(ready, failed)
    }
    let update: (next: View) => void
    function Lens() {
      const [view, set] = useState<View | null>(null)
      update = set
      const subject = useOne(() => (
        <GLTFData data={data} render={gltf => model === 'carpet'
          ? <Rug data={data} gltf={gltf} />
          : <GLTFNode gltf={gltf} node={0} matrix={studio === 'sunset' && model === 'board' ? upright : undefined} />
        } />
      ))
      if (!view) return null
      const { width, height, camera, matrix } = view
      const lighting = studio === 'afterglow' ? (
        <Pass lights>
          <DirectionalLight position={[-4, 3.5, -1.4]} color={[1, .36, .09]} intensity={5} />
          <DirectionalLight position={[5, 3, 2]} color={[1, .82, .59]} intensity={1} />
          <DirectionalLight position={[-2, -2.5, 4]} color={[1, .25, .14]} intensity={1.5} />
          <Environment preset={model === 'lock' ? 'field' : 'pisa'} gain={model === 'lock' ? 2.5 : 1.95}>
            {provide(MatrixContext, matrix ?? null, subject)}
          </Environment>
        </Pass>
      ) : (
        <Pass lights>
          <DirectionalLight position={[-3, 5, 4]} color={[1, .85, .64]} intensity={2.15} />
          <DirectionalLight position={[3, 2, -4]} color={[1, .88, .72]} intensity={3.2} />
          <DirectionalLight position={[2, 1, 5]} color={[.76, .88, 1]} intensity={.78} />
          <Environment preset="pisa" gain={1.08}>
            {subject}
          </Environment>
        </Pass>
      )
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
                {lighting}
              </OrbitCamera>
            </RenderTarget>
            {QueueReconciler.quote(yeet(firstFrame))}
          </Suspense>
        </Canvas>
      )
    }
    const root = render(provide(DeviceContext, device, <Queue><Lens /></Queue>))
    return {
      draw(camera, matrix) {
        const ratio = Math.min(1.5, devicePixelRatio, 1250 / canvas.clientHeight, 2400 / canvas.clientWidth)
        const width = Math.round(canvas.clientWidth * ratio)
        const height = Math.round(canvas.clientHeight * ratio)
        if (canvas.width !== width) canvas.width = width
        if (canvas.height !== height) canvas.height = height
        update({ camera, width, height, matrix })
      },
      dispose() { unmount(root) },
    }
  }
  return { mount, dispose: release }
}
