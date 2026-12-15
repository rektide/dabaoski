// Progressive enhancements only: every plate, source note and SVG link is HTML.
(() => {
  const get = id => document.getElementById(id)
  const root = document.documentElement
  const checks = [...document.querySelectorAll(".pick input")]
  const ink = get("ink")
  const panel = get("compare")
  const key = "le-baoski/diagram-picks"
  const picks = () => checks.filter(c => c.checked).map(c => c.value)
  const setPicks = ids => checks.forEach(c => { c.checked = ids.includes(c.value) })
  const params = () => new URLSearchParams(location.hash.slice(1))
  const fragment = (mode, ids) => `#${mode}=${ids.join(",")}&ink=${ink.value}`

  // A saved URL works even in file viewers which refuse origin storage.
  function update() {
    const ids = picks()
    const mode = params().has("pair") ? "pair" : params().has("picks") ? "picks" : null
    const chosen = mode === "pair" ? params().get("pair").split(",") : ids
    const visible = checks.filter(c => chosen.includes(c.value)).map(c => c.value)
    root.dataset.ink = ink.value
    root.classList.toggle("comparing", !!mode)
    panel.hidden = !mode
    get("count").textContent = ids.length
    get("shortlist").href = fragment("picks", ids)
    get("clear").hidden = !ids.length || mode === "pair"
    for (const c of checks) get(c.value).hidden = !!mode && !visible.includes(c.value)
    if (mode) {
      panel.querySelector("h2").textContent = mode === "pair" ? "Side by side" : "Shortlist"
      get("guide").textContent = visible.length
        ? `${visible.join(" · ")} — Copy the page address to keep this selection and ink.`
        : "Pick drawings in the book to compare them here."
      history.replaceState(null, "", fragment(mode, visible))
    }
    try { sessionStorage.setItem(key, ids.join(",")) } catch { /* URL alone is sufficient. */ }
  }

  function navigate() {
    const hash = params()
    if (hash.has("picks")) setPicks(hash.get("picks").split(","))
    if ([...ink.options].some(o => o.value === hash.get("ink"))) ink.value = hash.get("ink")
    update()
    if (!panel.hidden) {
      panel.querySelector("h2").focus()
      window.scrollTo(0, 0)
    } else {
      get(location.hash.slice(1))?.scrollIntoView()
    }
  }

  try { setPicks((sessionStorage.getItem(key) || "").split(",")) } catch { setPicks([]) }
  for (const c of checks) c.addEventListener("change", () => {
    const wasFocused = document.activeElement === c
    update()
    if (wasFocused && get(c.value).hidden) panel.querySelector("h2").focus()
  })
  get("clear").addEventListener("click", () => {
    setPicks([])
    update()
    panel.querySelector("h2").focus()
  })
  ink.addEventListener("change", update)
  window.addEventListener("hashchange", navigate)

  // Translate a virtual storage page across the three slot numbering systems.
  const page = get("page")
  const pages = document.querySelectorAll('[data-lens="pages"] rect')
  const zoom = document.querySelector('[data-lens="zoom"] path')
  const [title, , store, app, slot] = document.querySelectorAll('[data-lens="labels"] text')
  const description = get("G2").querySelector("desc")
  function inspect() {
    const n = page.valueAsNumber
    const span = start => `${start + n*64}–${start + n*64 + 63}`
    pages.forEach((rect, i) => rect.setAttribute("class", i === n ? "wash edge" : "shade edge"))
    const x = Number(pages[n].getAttribute("x"))
    zoom.setAttribute("d", `M${x} 74L21 107M${x+18} 74L184 107`)
    title.textContent = `Page ${n}`
    store.textContent = `Store ${span(0)}`
    app.textContent = `App ${span(128)}`
    slot.textContent = `Slot ${n*64} · 32 B`
    description.textContent = `Page ${n} of 0–21 covers store-local slots ${span(0)}, app-relative ${span(128)}, absolute ${span(512)}. Each 2 KiB page contains 64 slots of 32 bytes. Its first two 4-byte words form a header.`
    document.querySelector(".lens output").textContent =
      `Page ${n} · store ${span(0)} · app ${span(128)} · absolute ${span(512)}`
  }
  page.addEventListener("input", inspect)
  inspect()
  root.classList.add("live")
  navigate()
})()
