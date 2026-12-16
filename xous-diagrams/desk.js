// Native fragment links are also the index into the text edition.
(() => {
  const one = (selector) => document.querySelector(selector)
  const many = (selector) => [...document.querySelectorAll(selector)]
  const notes = one("#notes")
  const views = many(".view")
  const route = one("#route")
  const stage = one("#stage")
  const inspect = one("#inspect")
  const plates = many(".plate")
  const sheets = new Map(many("#notes article[data-section=Wiring]").map(el => [el.id, el.dataset.sheets.split(" ")]))
  const detail = one("#detail")
  const steps = many(".step")
  const diagrams = many("[data-pick]")
  const articles = many("#notes article")
  const routes = Object.fromEntries([...route.options].map(option => [option.value, option.dataset]))
  const permitted = (el, path) => !el.dataset.routes || el.dataset.routes.split(" ").includes(path)
  const supports = (id, path) => permitted(steps.find(el => el.dataset.pick === id) || notes, path)
  const hash = (id, path) => {
    const options = sheets.get(id)
    if (options && options[0] !== "legacy") {
      return `#${id}${options.includes(sheet) && options[0] !== sheet ? "~" + sheet : ""}`
    }
    return `#${id}${path === "touch" || !supports(id, path) ? "" : "~" + path}`
  }
  let current
  let view
  let path
  let sheet

  function reveal(target, canvas, force) {
    if (!target || !canvas) return
    const area = canvas.getBoundingClientRect()
    const rect = target.getBoundingClientRect()
    const top = area.top + (canvas.querySelector(".lane-head")?.offsetHeight || 0)
    if (force || rect.top < top || rect.bottom > area.bottom) {
      canvas.scrollTop += (rect.top + rect.bottom - top - area.bottom) / 2
    }
    if (!target.classList.contains("step") && (force || rect.left < area.left || rect.right > area.right)) {
      canvas.scrollLeft += (rect.left + rect.right - area.left - area.right) / 2
    }
  }

  function setNavLink(selector, target) {
    const link = one(selector)
    if (target) link.href = hash(target.id, path)
    else link.removeAttribute("href")
  }

  function show() {
    let [id, requested] = location.hash.slice(1).split("~")
    const text = id === "notes" || id.startsWith("text-")
    const article = articles.find(item => item.id === id) || articles[0]
    id = article.id
    const before = view
    view = text ? notes : views.find(el => el.dataset.view === article.dataset.section)
    document.body.classList.toggle("reading", text)
    for (const panel of [...views, notes]) panel.hidden = panel !== view
    one("aside").hidden = text
    many("header nav a").forEach((el, i) => {
      if ([...views, notes][i] === view) el.setAttribute("aria-current", "page")
      else el.removeAttribute("aria-current")
    })
    if (text) {
      const anchor = document.getElementById(location.hash.slice(1)) || notes
      document.title = "Text & sources · Xous · Dabaoski"
      anchor.scrollIntoView()
      return
    }
    const options = sheets.get(id)
    const oldSheet = sheet
    sheet = options?.includes(requested) ? requested : options?.[0]
    const earlier = !sheet || sheet === "legacy"
    one(".foot a").textContent = earlier ? "L · earlier model + sources" : "D · wiring + sources"
    if (sheet) {
      for (const el of plates) el.hidden = el.dataset.sheet !== sheet
      for (const link of many("[data-map]")) {
        if (link.dataset.map === sheet) link.setAttribute("aria-current", "true")
        else link.removeAttribute("aria-current")
      }
      view.querySelector("h2").textContent = one(".plate:not([hidden]) h3").textContent
      one("#edition").textContent = earlier ? "Earlier execution model L · f9d848c7" : "Wiring snapshot D · 90dab07c"
    }
    const chosen = Object.hasOwn(routes, requested) ? requested : "touch"
    const oldPath = path
    path = supports(id, chosen) ? chosen : Object.keys(routes).find(key => supports(id, key))
    route.value = path
    if (path !== oldPath) {
      for (const el of many("[data-routes]")) el.toggleAttribute("hidden", !permitted(el, path))
      one(".schedule").textContent = routes[path].info
      stage.replaceChildren(...steps.filter(el => !el.hidden).map(el =>
        new Option(el.querySelector(".action b").textContent + " · " +
          el.querySelector(".action span").firstChild.textContent, el.dataset.pick)))
    }
    if (article.dataset.section === "Execution") stage.value = id
    const active = articles.filter(item => item.dataset.section === article.dataset.section &&
      (!sheet || sheets.get(item.id).includes(sheet)) && supports(item.id, path))
    if (sheet) {
      if (oldSheet !== sheet) inspect.replaceChildren(...active.map(el =>
        new Option(el.querySelector(".locator").textContent.split(" ")[1] + " · " + el.querySelector("h3").textContent, el.id)))
      inspect.value = id
    }
    const index = active.indexOf(article)
    current = id
    document.title = `${article.querySelector("h3").textContent} · Xous · Dabaoski`
    const clone = article.cloneNode(true)
    clone.removeAttribute("id")
    clone.removeAttribute("tabindex")
    detail.replaceChildren(clone)
    for (const link of detail.querySelectorAll('a[href^="#"]')) {
      link.href = hash(link.hash.slice(1), path)
    }
    detail.scrollTop = 0
    const selected = diagrams.filter(el => el.dataset.pick === id && !el.closest("[hidden]"))
    for (const el of diagrams) {
      if (selected.includes(el)) el.setAttribute("aria-current", "step")
      else el.removeAttribute("aria-current")
      el.setAttribute("href", hash(el.dataset.pick, path))
    }
    setNavLink("#prev", active[index-1])
    setNavLink("#next", active[index+1])
    one("#pin").href = hash(id, path)
    one("#count").textContent = `${sheet ? "Note" : "Step"} ${index + 1} of ${active.length}`
    const summary = view.dataset.view === "Execution" && (before !== view || path !== oldPath) ? routes[path].info : ""
    one(".sr").textContent = `${article.querySelector(".locator").textContent}. ${document.title}. ${summary}`
    const canvas = view.querySelector(".canvas")
    if (index === 0) canvas.scrollTo(0, 0)
    else if (!selected.includes(document.activeElement) || !document.activeElement.closest(".blueprint")) {
      reveal(selected.find(el => el.querySelector(".index")) || selected[0], canvas, before !== view || oldPath !== path || oldSheet !== sheet)
    }
    if (before !== view || !window.matchMedia("(min-width: 64rem) and (min-height: 41rem)").matches) {
      window.scrollTo(0, 0)
    }
  }

  for (const el of many(".zoom, .fit")) {
    el.addEventListener("click", () => {
      const canvas = view.querySelector(".canvas")
      const mode = el.matches(".fit") ? "fit-all" : "large"
      const enabled = !canvas.classList.contains(mode)
      canvas.classList.remove("fit-all", "large")
      if (enabled) canvas.classList.add(mode)
      for (const button of view.querySelectorAll("button")) {
        button.setAttribute("aria-pressed", String(button === el && enabled))
        if (button.matches(".zoom")) button.textContent = canvas.classList.contains("large") ? "Reduce" : "Enlarge"
      }
      if (current !== sheet && current !== "loan") reveal(view.querySelector('[aria-current="step"]'), canvas, true)
    })
  }
  route.addEventListener("change", () => { location.hash = hash(routes[route.value].target, route.value) })
  stage.addEventListener("change", () => { location.hash = hash(stage.value, path) })
  inspect.addEventListener("change", () => { location.hash = hash(inspect.value, path) })
  one(".read-note").addEventListener("click", () => {
    detail.focus({preventScroll:true})
    one("aside").scrollIntoView()
  })
  addEventListener("hashchange", show)
  document.addEventListener("keydown", event => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey || view === notes ||
        event.target.closest("select, input, textarea, [contenteditable]")) return
    const link = event.key === "]" ? one("#next") : event.key === "[" ? one("#prev") : null
    if (link?.hasAttribute("href")) {
      event.preventDefault()
      link.click()
    }
  })
  one("#prev").title = "Previous step ["
  one("#next").title = "Next step ]"
  document.documentElement.classList.add("js")
  show()
})()
