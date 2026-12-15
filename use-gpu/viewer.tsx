import React, { render, unmount, useResource, useState, yeet, type LiveElement } from '@use-gpu/live'
import { QueueReconciler, Suspense } from '@use-gpu/frame'
import { GLTFData, GLTFModel, type GLTF } from '@use-gpu/gltf'
import { AutoCanvas, WebGPU } from '@use-gpu/webgpu'
import { tonemapACES } from '@use-gpu/wgsl/tonemap/aces.wgsl'
import {
  DirectionalLight, Environment, OrbitCamera, Pass, RawFullScreen, RenderTarget,
  useDeviceContext, useRenderContext,
} from '@use-gpu/workbench'
import { bindCamera, overview, projection } from './camera.ts'

const ink = document.querySelector<HTMLInputElement>('#ink')!

function Camera({ canvas, children }: { canvas: HTMLCanvasElement, children?: LiveElement }) {
  const { width, height } = useRenderContext()
  const home = overview(width / height)
  const [camera, update] = useState({ home, view: home })
  const view = camera.home === home ? camera.view : home
  useResource(dispose => dispose(bindCamera(canvas, home, view, next => update({ home, view: next }))), [home])

  // Frame the whole angled board at the focal plane. Zoom narrows the lens
  // rather than driving the camera through the components.
  const { radius, fov, near, far } = projection(view, width / height)
  return (
    <OrbitCamera radius={radius} near={near} far={far} fov={fov}
      pitch={view.pitch} bearing={view.bearing} target={view.target}>
      {children}
    </OrbitCamera>
  )
}

function Board({ gltf }: { gltf: GLTF }) {
  const [visible, show] = useState(ink.checked)
  useResource(dispose => {
    const change = () => show(ink.checked)
    ink.addEventListener('change', change)
    dispose(() => ink.removeEventListener('change', change))
  }, [])

  // Keep node indices and all native buffer bindings intact. Only the
  // silkscreen group's child list changes; the root still maps mm to m.
  if (visible) return <GLTFModel gltf={gltf} />
  const nodes = gltf.nodes?.map(node =>
    node.name === 'Baochip silkscreen:1' ? { ...node, children: undefined } : node)
  return <GLTFModel gltf={{ ...gltf, nodes }} />
}

type Events = { ready: () => void, failed: (reason: unknown) => void }

function Studio({ canvas, gltf, ready, failed }: { canvas: HTMLCanvasElement, gltf: GLTF } & Events) {
  const device = useDeviceContext()
  useResource(() => { device.lost.then(failed) }, [device])
  return (
    <Suspense>
      <RenderTarget colorSpace="linear" format="rgba16float" samples={4}
        then={texture => (
          <Pass mode="fullscreen">
            <RawFullScreen texture={texture} filter={tonemapACES} />
          </Pass>
        )}>
        <Camera canvas={canvas}>
          <Pass lights shadows>
            <DirectionalLight position={[-.026, .052, -.021]} color={[1, .95, .87]} intensity={2.35}
              shadowMap={{ size: [1024, 1024], span: [.05, .05], depth: [0, .1], bias: [0, .001, .00004], blur: 2 }} />
            <DirectionalLight position={[4, 3, 6]} color={[.76, .86, 1]} intensity={1.25} />
            <Environment preset="pisa" gain={.85}>
              <Board gltf={gltf} />
            </Environment>
          </Pass>
        </Camera>
      </RenderTarget>
      {QueueReconciler.quote(yeet(ready))}
    </Suspense>
  )
}

export function start(canvas: HTMLCanvasElement, data: ArrayBuffer, { ready, failed }: Events) {
  const root = render(
    <WebGPU fallback={error => { failed(error); return null }} onError={failed}>
      <AutoCanvas canvas={canvas} events={false} picking={false} backgroundColor={[0, 0, 0, 0]}>
        <GLTFData data={data} render={gltf => <Studio canvas={canvas} gltf={gltf} ready={ready} failed={failed} />} />
      </AutoCanvas>
    </WebGPU>,
  )
  return () => unmount(root)
}
