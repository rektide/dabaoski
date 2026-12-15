-- pandoc lua pinout/render.lua [--check]    (Pandoc 3.1.11.1)
-- Publish sibling <slug>.md manuscripts. Art direction belongs to the
-- edition; the writer only needs headings, links and two named quotes.
local path = pandoc.path
local stringify = pandoc.utils.stringify
local check = arg[1] == "--check"
assert(not arg[1] or check, "usage: pandoc lua pinout/render.lua [--check]")

local cuts = {
  index = { plate = "rug/loom-royal-bus.svg" },
  presence = { plate = "rug/dabao-pile.webp", theme = "pile",
    alt = "Dabao v3c on a wool carpet · studio render of the development board" },
  -- Add `at = "section-id", print = "rug/noir-interchange.webp"` to
  -- place a second print at a change of subject, just before that H2.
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

local function render(page, site, template)
  local doc = page.doc:walk {
    Link = export_link,
    Table = data_table,
    CodeBlock = function(code)
      code.attributes.tabindex = "0"
      return code
    end,
    Figure = function(fig)
      -- A standalone image doubles as a link to the full-size plate.
      return fig:walk { Image = function(img) return pandoc.Link({ img }, img.src) end }
    end
  }
  local heading = doc.blocks:remove(1)
  assert(heading and heading.t == "Header" and heading.level == 1, page.slug .. ": expected # title")
  heading.attributes.tabindex = "-1"
  local cut = cuts[page.slug] or {}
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
        if cut.at == id then
          local art = pandoc.Image({}, "../" .. cut.print)
          art.classes:insert("interlude")
          art.attributes.alt = ""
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
  assert(not cut.at or printed, page.slug .. ": missing section " .. tostring(cut.at))
  local articles = {}
  for i, item in ipairs(site) do
    articles[i] = { number = item.number, title = item.doc.meta.title,
      href = item.slug .. ".html", current = item == page }
  end
  local result = pandoc.Pandoc(body, {
    title = doc.meta.title, description = doc.meta.description,
    heading = pandoc.MetaBlocks { heading }, start = heading.identifier,
    opening = pandoc.MetaBlocks(opening), sections = sections, articles = articles,
    number = page.number, plate = cut.plate or "rug/dusk-switchback.webp",
    theme = cut.theme, alt = cut.alt
  })
  return pandoc.write(result, "html5", {
    template = template, wrap_text = "none", highlight_style = "none"
  }) .. "\n"
end

pandoc.system.with_working_directory(path.directory(arg[0]), function()
  local template = pandoc.template.compile(read("page.template"))
  local site = {}
  for _, file in ipairs(pandoc.system.list_directory(".")) do
    local slug = file:match("^([a-z][a-z0-9%-]*)%.md$")
    if slug then
      local doc = pandoc.read(read(file), "markdown+gfm_auto_identifiers-raw_html")
      assert(doc.meta.title and doc.meta.description, file .. ": expected title and description")
      site[#site + 1] = { slug = slug, doc = doc }
    end
  end
  table.sort(site, function(a, b)
    if a.slug == "index" or b.slug == "index" then return b.slug ~= "index" end
    return a.slug < b.slug
  end)
  assert(site[1] and site[1].slug == "index", "expected index.md")
  for i, page in ipairs(site) do page.number = string.format("%02d", i) end
  for _, page in ipairs(site) do page.html = render(page, site, template) end
  for _, page in ipairs(site) do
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
