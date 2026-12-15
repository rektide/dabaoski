const statusLine = document.querySelector<HTMLElement>('#status')!
const still = document.querySelector<HTMLImageElement>('#still')!
const help = document.querySelector<HTMLElement>('#help')!
const controls = document.querySelector<HTMLElement>('#controls')!
const photos = document.querySelector<HTMLElement>('#photos')!
const engine = document.querySelector<HTMLElement>('#engine')!
let canvas = document.querySelector('canvas')!
let dispose: (() => void) | undefined

function show(engineName: string) {
  engine.textContent = engineName
  still.hidden = statusLine.hidden = photos.hidden = true
  canvas.inert = help.hidden = controls.hidden = false
}

function showPhotos(reason: string) {
  dispose?.()
  dispose = undefined
  canvas.inert = help.hidden = controls.hidden = true
  statusLine.textContent = reason
  still.hidden = statusLine.hidden = photos.hidden = false
}

const angles = photos.querySelectorAll('button')
for (const button of angles) {
  button.addEventListener('click', () => {
    for (const other of angles) other.setAttribute('aria-pressed', String(button === other))
    still.src = button.dataset.src!
    still.alt = button.dataset.alt!
  })
}

async function webgl(data: ArrayBuffer) {
  // A WebGPU context stays bound even after device loss. Start with a fresh canvas.
  dispose?.()
  dispose = undefined
  const replacement = canvas.cloneNode(false) as HTMLCanvasElement
  replacement.inert = true
  canvas.replaceWith(replacement)
  canvas = replacement
  statusLine.textContent = 'Opening WebGL 2…'
  statusLine.hidden = still.hidden = false
  controls.hidden = help.hidden = true
  try {
    const { start } = await import('./webgl.js')
    dispose = await start(canvas, data, () => showPhotos('Graphics connection lost · still views'))
    show('WebGL 2')
  } catch (error) {
    console.warn('WebGL 2 could not start:', error)
    showPhotos('3D unavailable · still views')
  }
}

async function boot() {
  const renderer = new URLSearchParams(location.search).get('renderer')
  if (location.protocol === 'file:') return showPhotos('Still views · open via localhost for 3D')
  if (renderer === 'stills') return showPhotos('Still views')
  statusLine.textContent = 'Loading the board…'
  const response = await fetch('../dabao/branded.glb')
  if (!response.ok) throw new Error(`Model: HTTP ${response.status}`)
  const data = await response.arrayBuffer()
  if (!navigator.gpu || renderer === 'webgl') return webgl(data)

  statusLine.textContent = 'Opening Use.GPU…'
  let switching = false
  const fallback = (error: unknown) => {
    if (switching) return
    switching = true
    clearTimeout(timeout)
    console.warn('Trying WebGL 2:', error)
    // Let Use.GPU finish the current render before disposing its root.
    queueMicrotask(() => webgl(data))
  }
  const timeout = setTimeout(() => fallback('No first WebGPU frame'), 15000)
  try {
    const { start } = await import('./viewer.js')
    if (switching) return
    dispose = start(canvas, data, {
      ready() {
        if (switching || !canvas.inert) return
        clearTimeout(timeout)
        show('Use.GPU')
      },
      failed: fallback,
    })
  } catch (error) {
    fallback(error)
  }
}

boot().catch(error => {
  console.warn(error)
  showPhotos('Model unavailable · still views')
})
