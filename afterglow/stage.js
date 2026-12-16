// Both transparent stages use the same 36 mm aperture and ZYX placement.
// The imported PCB and lock have different native origins and long axes.
const radius = .122
const lens = { radius, near: .04, far: .24, pitch: 0, bearing: 0,
  target: [0, 0, 0], fov: 2 * Math.atan(.036 / (2 * radius)) }

function placement(board, t) {
  const spin = t - .22 * Math.sin(2 * t) + (board ? Math.PI / 2 - .42 : -Math.PI - .14)
  const yaw = .42 * Math.cos(t) + .16 * Math.sin(t)
  const bank = .19 + .075 * Math.sin(t)
  const degrees = 180 / Math.PI
  const matrix = new DOMMatrix().rotateSelf(spin * degrees, yaw * degrees, bank * degrees)
  if (board) matrix.translateSelf(0, -.0011, 0)
  else matrix.rotateSelf(-90).scaleSelf(.82, .82, .82)
  return matrix.toFloat32Array()
}

async function webgl() {
  const { createStage } = await import("../use-gpu/webgl.js")
  return {
    dispose() {},
    async mount(canvas, _name, data, ready, failed) {
      const stage = await createStage(canvas, { subject: data }, failed)
      const model = stage.models.subject
      model.matrixAutoUpdate = false
      // Keep the turntable's studio reflections, but pick up the room's
      // back-left lamp, right window and madder rug.
      const studio = model.parent
      const [key, fill] = studio.children.filter(node => node.isDirectionalLight)
      key.position.set(-4, 3.5, -1.4)
      key.color.setHex(0xff9a4a)
      key.intensity = 5
      fill.position.set(5, 1.5, 4)
      fill.color.setHex(0xffe8c8)
      fill.intensity = 1.25
      const bounce = studio.children.find(node => node.isHemisphereLight)
      bounce.color.setHex(0xffe0be)
      bounce.groundColor.setHex(0xac4031)
      studio.environmentIntensity = .44
      model.traverse(node => {
        if (!node.isMesh) return
        node.material.onBeforeCompile = shader => {
          shader.fragmentShader = shader.fragmentShader.replace("#include <opaque_fragment>", `
            float lamp = smoothstep(-.012, .021, vViewPosition.x - .8 * vViewPosition.y);
            float rug = smoothstep(.0, .015, vViewPosition.y);
            outgoingLight *= mix(vec3(.95, .86, .83), vec3(1.44, .94, .60), lamp);
            outgoingLight *= mix(vec3(1.), vec3(.86, .59, .54), rug);
            #include <opaque_fragment>
          `)
        }
      })
      return {
        dispose: stage.dispose,
        draw(camera, matrix) {
          model.matrix.fromArray(matrix)
          model.matrixWorldNeedsUpdate = true
          stage.draw(camera)
          if (ready) {
            // Don't stall the reader with a synchronous readback during
            // shader compilation. Wait for a fence after the actual draw.
            const gl = canvas.getContext("webgl2")
            const fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0)
            if (!fence) throw new Error("WebGL fence unavailable")
            gl.flush()
            const done = ready
            ready = null
            requestAnimationFrame(function check() {
              if (!canvas.isConnected) return gl.deleteSync(fence)
              const status = gl.clientWaitSync(fence, 0, 0)
              if (status === gl.TIMEOUT_EXPIRED) return requestAnimationFrame(check)
              gl.deleteSync(fence)
              if (status === gl.WAIT_FAILED) failed(new Error("WebGL frame failed"))
              else done()
            })
          }
        },
      }
    },
  }
}

async function webgpu(failed) {
  const adapter = await navigator.gpu.requestAdapter()
  if (!adapter) return null
  const { start } = await import("../use-gpu/scenes/gpu.js")
  return start(adapter, failed, "afterglow")
}

async function warm(open, objects, assets, lost) {
  const layers = new Map()
  let renderer, live = false, disposed = false
  function dispose() {
    disposed = true
    for (const { canvas, layer } of layers.values()) {
      canvas.remove()
      layer?.dispose()
    }
    renderer?.dispose()
  }
  function draw(item, t) {
    layers.get(item).layer.draw(lens, placement(item.board, t))
  }

  // One deadline for device acquisition, pipeline creation and both draws.
  // A late device or mount must never put its canvas back after fallback.
  let failed
  const failure = new Promise((_, reject) => {
    failed = error => {
      if (disposed) return
      if (live) lost(error)
      else reject(error)
    }
  })
  const timer = setTimeout(() => failed(new Error("First frame timed out")), 15000)
  async function prepare() {
    renderer = await open(failed)
    if (!renderer) return null
    if (disposed) return renderer.dispose()
    await Promise.all(objects.map(async (item, index) => {
      const canvas = document.createElement("canvas")
      canvas.setAttribute("aria-hidden", "true")
      item.host.append(canvas)
      const entry = { canvas }
      layers.set(item, entry)
      let ready
      const painted = new Promise(resolve => { ready = resolve })
      entry.layer = await renderer.mount(canvas, item.host.dataset.model, assets[index], ready, failed)
      if (disposed) return entry.layer.dispose()
      draw(item, item.board ? 0 : Math.PI)
      await painted
    }))
    return { draw, dispose }
  }
  try {
    const stage = await Promise.race([prepare(), failure])
    live = true
    return stage
  } catch (error) {
    dispose()
    console.warn("Stage unavailable:", error)
    return null
  } finally {
    clearTimeout(timer)
  }
}

export async function light(objects, preference, lost) {
  const assets = await Promise.all(objects.map(async ({ board }) => {
    const path = board ? "../dabao/branded.glb" : "../hardware/padlock.glb"
    const response = await fetch(new URL(path, import.meta.url), { signal: AbortSignal.timeout(20000) })
    if (!response.ok) throw new Error(`${response.url}: HTTP ${response.status}`)
    const data = await response.arrayBuffer()
    const header = new DataView(data)
    if (header.getUint32(0, true) !== 0x46546c67 || header.getUint32(8, true) !== data.byteLength) {
      throw new Error(`Incomplete GLB: ${response.url}`)
    }
    return data
  }))
  if (navigator.gpu && preference !== "webgl") {
    const stage = await warm(webgpu, objects, assets, lost)
    if (stage) return stage
  }
  return warm(webgl, objects, assets, lost)
}
