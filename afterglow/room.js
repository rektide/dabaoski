// Classic script for local-file reading. Only the live shot imports a module.
(() => {
  const url = new URL(location.href)
  const options = url.searchParams
  // The public homepage and the Afterglow edition share this script.
  const scriptUrl = document.currentScript.src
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
  const control = room.querySelector("button")
  const reduced = matchMedia("(prefers-reduced-motion: reduce)")
  const stills = location.protocol === "file:" || options.get("renderer") === "stills"
  const objects = Array.from(room.querySelectorAll(".object")).map(host => ({
    host, image: host.querySelector("img"), board: host.dataset.model === "board",
  }))
  const period = 12000
  const tau = 2 * Math.PI
  let elapsed = options.get("pose") === "lock" ? period / 2 : 0
  let playing = !options.has("pose") && !reduced.matches
  let visible = false
  let frame = 0
  let previous

  // Rotate along the long edge, with a little yaw to open up the socket.
  // Both images are complete at every point in the dissolve (as in Key change).
  function draw() {
    const t = tau * elapsed / period
    const spin = t - .22 * Math.sin(2 * t)
    const yaw = .42 * Math.cos(t) + .16 * Math.sin(t)
    const bank = .19 + .13 * Math.sin(t)
    const x = Math.max(0, Math.min(1, .5 - Math.cos(t - .14)))
    const mix = x * x * (3 - 2 * x)
    for (const item of objects) {
      const { host, board, stage, image } = item
      const opacity = board ? 1 - mix : mix
      host.style.opacity = opacity
      if (!opacity) continue
      if (stage) {
        const model = stage.models.subject
        model.position.set(0, 0, 0)
        model.rotation.set(spin + (board ? Math.PI / 2 - .42 : -Math.PI - .14), yaw, bank, "ZYX")
        if (board) model.translateY(-.0011)
        else model.rotateZ(-Math.PI / 2)
        stage.draw(item.lens)
      } else {
        const face = Math.abs(Math.cos(t))
        image.style.transform = `perspective(650px) rotate(${bank - .19}rad) rotateX(${.72 * Math.sin(t)}rad) scaleY(${.56 + .44 * face})`
      }
    }
  }

  async function mount(item, createStage) {
    const modelPath = item.board ? "../dabao/branded.glb" : "../hardware/padlock.glb"
    const response = await fetch(new URL(modelPath, scriptUrl))
    if (!response.ok) throw new Error(`${response.url}: HTTP ${response.status}`)
    const canvas = document.createElement("canvas")
    canvas.setAttribute("aria-hidden", "true")
    const stage = await createStage(canvas, { subject: await response.arrayBuffer() }, () => {
      item.host.classList.remove("live")
      canvas.remove()
      item.stage?.dispose()
      item.stage = null
      draw()
    })
    const model = stage.models.subject
    // Relight the turntable's existing studio, keeping the PMREM reflections.
    // The lamp is behind the board at left; the window is at camera right.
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
    // Tint the studio reflections with the amber pool on the left wall
    // and the madder rug below. View-space distances are in metres.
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
    if (!item.board) model.scale.setScalar(.82)
    const radius = .122
    item.lens = { radius, near: .04, far: .24, pitch: 0, bearing: 0,
      target: [0, 0, 0], fov: 2 * Math.atan(.036 / (2 * radius)) }
    item.host.append(canvas)
    item.stage = stage
    draw()
    item.host.classList.add("live")
  }

  let started = false
  async function light() {
    if (stills || started) return
    started = true
    const { createStage } = await import("../use-gpu/webgl.js")
    await Promise.all(objects.map(item => mount(item, createStage)))
  }

  function tick(now) {
    // Don't skip across the dissolve after a slow frame or tab switch.
    if (previous !== undefined) elapsed = (elapsed + Math.min(100, now - previous)) % period
    previous = now
    draw()
    frame = requestAnimationFrame(tick)
  }

  function sync() {
    control.textContent = playing ? "Pause" : "Play"
    control.classList.toggle("playing", playing)
    cancelAnimationFrame(frame)
    previous = undefined
    if (!visible || document.hidden) return
    if (playing || options.get("renderer") === "webgl") {
      light().catch(error => console.warn("Using the rendered cutouts:", error))
    }
    if (playing) frame = requestAnimationFrame(tick)
  }

  control.addEventListener("click", () => { playing = !playing; sync() })
  document.addEventListener("visibilitychange", sync)
  reduced.addEventListener("change", () => {
    if (reduced.matches) { playing = false; sync() }
  })
  new ResizeObserver(draw).observe(room)
  draw()
  sync()
  control.hidden = false
  new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting
    sync()
  }).observe(room)
})()
