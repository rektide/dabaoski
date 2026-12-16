// Classic script for local-file reading. Only the live shot imports a module.
(() => {
  const url = new URL(location.href)
  const options = url.searchParams
  const border = document.querySelector(".binding select")
  if (options.get("editable") === "true") document.body.contentEditable = "true"
  if (Array.from(border.options).some(item => item.value === options.get("border"))) {
    border.value = options.get("border")
  }
  document.documentElement.dataset.border = border.value
  border.parentElement.hidden = false
  border.addEventListener("change", () => {
    document.documentElement.dataset.border = border.value
    const next = new URL(location.href)
    next.searchParams.set("border", border.value)
    // Some browsers restrict file: history to the original query.
    try { history.replaceState(history.state, "", next) }
    catch (error) { if (error.name !== "SecurityError") throw error }
  })

  const room = document.querySelector(".room")
  const turn = room.querySelector(".turn")
  const control = room.querySelector("button")
  const reduced = matchMedia("(prefers-reduced-motion: reduce)")
  const renderer = options.get("renderer")
  const stills = location.protocol === "file:" || renderer === "stills"
  const objects = Array.from(room.querySelectorAll(".object")).map(host => ({
    host, image: host.querySelector("img"), board: host.dataset.model === "board",
  }))
  const period = 12000
  const tau = 2 * Math.PI
  let elapsed = options.get("pose") === "lock" ? period / 2 : 0
  let playing = !options.has("pose") && !reduced.matches
  // A named pose plus an explicit backend parks on the live frame for capture.
  let preview = options.has("pose") && !stills && ["webgl", "webgpu"].includes(renderer)
  let visible = false
  let due = false
  let loading = false
  let ready = stills
  let stage
  let reveal = 0
  let frame = 0
  let previous

  // One clock for the roll, whole-object dissolve, lift and soft shadow.
  function draw() {
    const t = tau * elapsed / period
    const x = Math.max(0, Math.min(1, .5 - Math.cos(t - .14)))
    const mix = x * x * (3 - 2 * x)
    room.style.setProperty("--lift", (-Math.sin(2 * t)).toFixed(4))
    for (const item of objects) {
      const { host, board, image } = item
      const opacity = board ? 1 - mix : mix
      host.style.opacity = opacity
      if (!opacity) continue
      if (stage) {
        try { stage.draw(item, t) }
        catch (error) { return lost(error) }
      } else {
        const face = Math.abs(Math.cos(t))
        image.style.transform = face === 1 ? "" :
          `perspective(650px) rotate(${.075 * Math.sin(t)}rad) rotateX(${.72 * Math.sin(t)}rad) scaleY(${.56 + .44 * face})`
      }
    }
  }

  function lost(error) {
    console.warn("Using rendered cutouts:", error)
    stage?.dispose()
    stage = null
    turn.style.removeProperty("--reveal")
    turn.classList.remove("live")
    draw()
  }

  async function prepare() {
    loading = true
    try {
      const { light } = await import("./stage.js")
      stage = await light(objects, renderer, lost)
    } catch (error) {
      lost(error)
    }
    ready = true
    sync()
  }

  function tick(now) {
    const step = previous === undefined ? 0 : Math.min(100, now - previous)
    previous = now
    if (stage && reveal < 1) {
      // Hold the opening pose through the whole handoff, even on slow GPUs.
      reveal = preview ? 1 : Math.min(1, reveal + step / 650)
      turn.style.setProperty("--reveal", reveal * reveal * (3 - 2 * reveal))
      if (reveal === 1) turn.classList.add("live")
    } else if (playing) {
      elapsed = (elapsed + step) % period
      draw()
    }
    if (playing) frame = requestAnimationFrame(tick)
  }

  function sync() {
    control.textContent = playing ? "Pause" : "Play"
    control.classList.toggle("playing", playing)
    cancelAnimationFrame(frame)
    previous = undefined
    if (!due || !visible || document.hidden || !(playing || preview)) return
    if (ready) frame = requestAnimationFrame(tick)
    else if (!loading) void prepare()
  }

  control.addEventListener("click", () => { preview = false; playing = !playing; sync() })
  document.addEventListener("visibilitychange", sync)
  reduced.addEventListener("change", () => {
    if (reduced.matches) { playing = false; sync() }
  })
  new ResizeObserver(() => { if (stage && visible && !document.hidden) draw() }).observe(turn)
  draw()
  sync()
  control.hidden = false
  new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting
    sync()
  }).observe(turn)

  // performance.now() already includes the time spent loading the page.
  function loaded() {
    setTimeout(() => { due = true; sync() }, Math.max(0, Math.ceil(3000 - performance.now())))
  }
  if (document.readyState === "complete") loaded()
  else window.addEventListener("load", loaded, { once: true })
})()
