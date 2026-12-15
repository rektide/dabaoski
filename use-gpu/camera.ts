const upright = Math.PI / 2

// World units are metres. The assembly's root puts the component face at +Y.
const wide = { target: [0, .0014, .0019], bearing: .32, pitch: .94, zoom: 1.03 }
const tall = { target: [.001, .0014, 0], bearing: -1.79, pitch: .98, zoom: 1.48 }
const details = {
  socket: { target: [-.016, .0026, .001], bearing: 1.14, pitch: .43, zoom: 2.3 },
  brand: { target: [.0116, .00152, 0], bearing: -upright, pitch: upright, zoom: 3.5 },
}

export type View = typeof wide
export const overview = (aspect: number) => aspect < .79 ? tall : wide

// The two 3D renderers use identical orbit angles, in radians, and metres.
export function projection(view: View, aspect: number) {
  const radius = .094
  const span = Math.max(.034, .053 / aspect) / view.zoom
  return { ...view, radius, fov: 2 * Math.atan(span / (2 * radius)), near: .03, far: .16 }
}

export function bindCamera(canvas: HTMLCanvasElement, home: View, view: View, change: (view: View) => void) {
  const controller = new AbortController()
  const { signal } = controller
  const set = (next: View) => change(view = next)
  const orbit = (x: number, y: number) => set({
    ...view, bearing: view.bearing + x,
    pitch: Math.min(upright, Math.max(-upright, view.pitch + y)),
  })
  const zoom = (factor: number) => set({
    ...view, zoom: Math.max(.65, Math.min(6, view.zoom * factor)),
  })
  for (const [id, preset] of Object.entries({ home, ...details })) {
    document.getElementById(id)!.addEventListener('click', () => set(preset), { signal })
  }
  document.getElementById('in')!.addEventListener('click', () => zoom(1.25), { signal })
  document.getElementById('out')!.addEventListener('click', () => zoom(.8), { signal })
  canvas.addEventListener('wheel', e => {
    if (e.ctrlKey || e.metaKey) return
    e.preventDefault()
    const delta = e.deltaY * (e.deltaMode === 0 ? 1 : 16)
    zoom(Math.exp(-delta * .0015))
  }, { signal, passive: false })
  canvas.addEventListener('keydown', e => {
    if (e.ctrlKey || e.metaKey || e.altKey) return
    switch (e.key) {
      case 'ArrowLeft': orbit(-.14, 0); break
      case 'ArrowRight': orbit(.14, 0); break
      case 'ArrowUp': orbit(0, .14); break
      case 'ArrowDown': orbit(0, -.14); break
      case '+': case '=': zoom(1.25); break
      case '-': zoom(.8); break
      case 'Home': set(home); break
      default: return
    }
    e.preventDefault()
  }, { signal })
  const pointers = new Map<number, PointerEvent>()
  const span = () => {
    const [a, b] = pointers.values()
    return Math.max(1, Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY))
  }
  canvas.addEventListener('pointerdown', e => {
    if (e.button !== 0) return
    canvas.setPointerCapture(e.pointerId)
    pointers.set(e.pointerId, e)
  }, { signal })
  canvas.addEventListener('lostpointercapture', e => pointers.delete(e.pointerId), { signal })
  canvas.addEventListener('pointermove', e => {
    const last = pointers.get(e.pointerId)
    if (!last) return
    const distance = pointers.size === 2 ? span() : 0
    pointers.set(e.pointerId, e)
    if (distance) zoom(span() / distance)
    else if (pointers.size === 1) {
      const speed = Math.PI / Math.min(canvas.clientWidth, canvas.clientHeight)
      orbit((e.clientX - last.clientX) * speed, (e.clientY - last.clientY) * speed)
    }
  }, { signal })
  return () => controller.abort()
}
