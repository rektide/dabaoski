-- pandoc lua pinout/render.lua [--check]    (Pandoc 3.1.11.1)
-- Publish sibling <slug>.md manuscripts. Art direction belongs to the
-- edition; the writer only needs headings, links and two named quotes.
local path = pandoc.path
local stringify = pandoc.utils.stringify
local check = arg[1] == "--check"
assert(not arg[1] or check, "usage: pandoc lua pinout/render.lua [--check]")

-- Reading order, running titles, headline accents (last N words), upper
-- prints and optional wordless cuts before a particular section.
local edition = {
  { slug = "index", topic = "Reboot", accent = 2, plate = "rug/loom-royal-bus.svg",
    at = "keep-the-public-keys", print = "white-russian/foil-cold-boot.webp" },
  { slug = "presence", topic = "Touch", accent = 1, plate = "rug/dabao-pile.webp",
    theme = "pile", alt = "Dabao v3c on a wool carpet · studio render of the development board" },
  { slug = "sign-in", topic = "Accounts", accent = 2, plate = "white-russian/dusk-bside.webp",
    at = "can-i-unplug-it-now", print = "spare/studio-seven-ten.webp" },
  { slug = "waiting", topic = "Waiting", accent = 3, plate = "dark-frames/tailwind.webp",
    at = "two-ways-to-wake-one-worker", print = "rug/dusk-switchback.webp" },
  { slug = "wrapped", topic = "Storage", accent = 2, plate = "rug/foil-kilim.webp",
    at = "back-through-xous", print = "rug/noir-interchange.webp" },
}

local function read(file)
  local f = assert(io.open(file, "rb"))
  local text = assert(f:read("a"))
  f:close()
  return text
end

local function export_link(link)
  local slug, suffix = link.target:gsub("^%./", ""):match("^([%w%-]+)%.md(.*)$")
  if slug and (suffix == "" or suffix:match("^[?#]")) then
    link.target = slug .. ".html" .. suffix
  end
  return link
end

local function data_table(t)
  local name = stringify(t.caption.long)
  local labels = {}
  -- Pandoc's simple pipe-table headers have no explicit scope.
  for _, row in ipairs(t.head.rows) do
    for _, cell in ipairs(row.cells) do
      cell.attributes.scope = "col"
      labels[#labels + 1] = stringify(cell.contents)
    end
  end
  if name == "" then name = table.concat(labels, ", ") end
  -- Attribute pairs, not a map: keep the serialized order reproducible.
  return pandoc.Div({ t }, pandoc.Attr("", { "table-wrap" }, {
    { "tabindex", "0" }, { "role", "region" }, { "aria-label", name }
  }))
end

local function classify(quote)
  if quote.t ~= "BlockQuote" then return end
  local p = quote.content[1]
  local mark = p and p.t == "Para" and p.content[1]
  if mark and mark.t == "Strong" then
    return ({ ["Donny."] = "donny", ["Walter."] = "walter" })[stringify(mark)]
  end
end

-- Only the diagram book's trusted plates inherit article inks. Keep the
-- original title, description and geometry; share plate.css across the page.
local function figure(fig)
  local code
  fig = fig:walk { Image = function(img)
    code = img.src:match("^%.%./diagrams/([A-J][1-4])%.svg$")
    if not code then return pandoc.Link({ img }, img.src) end
    local svg = read(img.src):gsub("<style>.-</style>", "")
    return pandoc.Link({ pandoc.RawInline("html", svg) }, img.src)
  end }
  if code then
    fig.identifier = code
    fig.classes:insert("diagram")
    local caption = fig.caption.long[1].content
    caption:insert(1, pandoc.Space())
    caption:insert(1, pandoc.Link("Plate " .. code, "../diagrams/index.html#" .. code,
      "", pandoc.Attr("", { "plate-code" }, {
        ["aria-label"] = "Plate " .. code .. " in the diagram book: text, sources and alternatives"
      })))
  end
  return fig
end

local function render(page, position, template)
  local doc = page.doc:walk {
    Link = export_link,
    Table = data_table,
    CodeBlock = function(code)
      code.attributes.tabindex = "0"
      return code
    end,
    Figure = figure
  }
  local heading = doc.blocks:remove(1)
  assert(heading and heading.t == "Header" and heading.level == 1, page.slug .. ": expected # title")
  heading.attributes.tabindex = "-1"
  if page.accent then
    local tail = pandoc.Inlines{}
    for _ = 1, 2 * page.accent - 1 do tail:insert(1, heading.content:remove()) end
    heading.content:insert(pandoc.Emph(tail))
  end
  local sections, body, opening = {}, pandoc.Blocks{}, pandoc.Blocks{}
  local notes = { donny = 0, walter = 0 }
  local story, printed = false, false
  for _, block in ipairs(doc.blocks) do
    local who = classify(block)
    if who then
      notes[who] = notes[who] + 1
      local id = who .. (notes[who] > 1 and "-" .. notes[who] or "")
      block = pandoc.Div(block.content, pandoc.Attr(id, { "reader-note", who }))
    elseif block.t == "Header" then
      assert(block.level > 1, page.slug .. ": more than one # title")
      if block.level == 2 then
        local id = block.identifier
        sections[#sections + 1] = { id = id, name = stringify(block.content) }
        if page.at == id then
          local art = pandoc.Image({}, "../" .. page.print)
          art.classes:insert("interlude")
          art.attributes.alt = ""
          art.attributes.loading = "lazy"
          body:insert(pandoc.Plain { art })
          printed = true
        end
      end
    elseif not story and block.t == "Para" then
      story = true
      block = pandoc.Div({ block }, pandoc.Attr("dude", { "lead" }))
    end
    if notes.donny == 0 or who == "donny" then opening:insert(block) else body:insert(block) end
  end
  assert(story and notes.donny == 1 and notes.walter > 0,
    page.slug .. ": expected story text, one **Donny.** quote and at least one **Walter.** quote")
  assert(not page.at or printed, page.slug .. ": missing section " .. tostring(page.at))
  local articles = {}
  for i, item in ipairs(edition) do
    articles[i] = { number = item.number, title = item.doc.meta.title, topic = item.topic,
      href = item.slug .. ".html", current = item == page }
  end
  local result = pandoc.Pandoc(body, {
    title = doc.meta.title, description = doc.meta.description,
    heading = pandoc.MetaBlocks { heading }, start = heading.identifier,
    opening = pandoc.MetaBlocks(opening), sections = sections, articles = articles,
    number = page.number, total = string.format("%02d", #articles),
    following = articles[position + 1] or {
      href = "../afterglow/index.html", topic = "Home", title = "Back to Da Baoski"
    },
    slug = page.slug, plate = page.plate, theme = page.theme, alt = page.alt
  })
  return pandoc.write(result, "html5", {
    template = template, wrap_text = "none", highlight_style = "none"
  })
end

pandoc.system.with_working_directory(path.directory(arg[0]), function()
  local template = pandoc.template.compile(read("page.template"), "page.template")
  for i, page in ipairs(edition) do
    local file = page.slug .. ".md"
    page.doc = pandoc.read(read(file), "markdown+gfm_auto_identifiers-raw_html")
    assert(page.doc.meta.title and page.doc.meta.description, file .. ": expected title and description")
    page.number = string.format("%02d", i)
  end
  for i, page in ipairs(edition) do page.html = render(page, i, template) end
  for _, page in ipairs(edition) do
    local file = page.slug .. ".html"
    if check then
      assert(read(file) == page.html, "stale: " .. file)
    else
      local f = assert(io.open(file, "wb"))
      assert(f:write(page.html))
      assert(f:close())
    end
    print(file)
  end
end)
