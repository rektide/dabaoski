// Each entry is a clean, reusable file. The live text and its placement are independent.
const pieces = [
  ["rug/studio-pile.webp", "Deep pile", "A green security key with gold traces on a red, indigo and jade wool rug."],
  ["rug/dabao-pile.webp", "Dabao v3c", "The green Dabao board with two switches and gold contact rows on a red, indigo and jade wool rug."],
  ["rug/loom-royal-bus.svg", "Royal bus", "A chip medallion sends golden traces through flowers and paired birds on a madder-red carpet.", "spread", "#162538"],
  ["rug/noir-deep-end.webp", "The deep end", "Ripples of sunlight cross a submerged Persian rug at the bottom of a turquoise pool.", "spread", "#003e46"],
  ["rug/loom-night-flight.svg", "Night flight", "A turquoise paisley carpet sails past a full moon above violet mountain peaks.", "spread", "#232037"],
  ["rug/noir-interchange.webp", "Interchange", "A yellow car drives a kilim freeway toward the Los Angeles skyline at sunset."],
  ["rug/dusk-vacancy.webp", "Vacancy", "A carpet rises out of the pool in a palm-lined motel courtyard, lit by a full moon and pink neon."],
  ["rug/dusk-switchback.webp", "Switchback", "A station wagon follows a woven road through desert mesas into a huge setting sun."],
  ["rug/foil-kilim.webp", "Kilim", "A fringed, gold-edged security key is itself a tiny ornate rug, set against a blazing orange sun.", "spread", "#46201c"],
  ["rug/foil-sundaze.webp", "Sundaze", "Tortoiseshell sunglasses on a rug reflect a bowling-ball sunset and a circuit-board highway.", "spread", "#211a2a"],
  ["white-russian/studio-on-the-rocks.webp", "On the rocks", "A key beside a cut-glass White Russian on a glossy bar lit by amber and mint neon."],
  ["white-russian/loom-sundown.svg", "Sundown", "A stream of cream hits angular ice against a sunset framed by palm leaves.", "spread", "#163239"],
  ["white-russian/noir-undertow.webp", "Undertow", "A luminous whirl of cream twists through coffee liqueur under a crescent moon.", "spread", "#181f2c"],
  ["white-russian/studio-poolside.webp", "Poolside", "An overhead view of a cream-marbled cocktail and security key on a napkin against jade tile."],
  ["white-russian/dusk-bside.webp", "B-side", "A tumbler of swirling coffee and cream spins on a turntable in front of red velvet curtains."],
  ["white-russian/foil-cold-boot.webp", "Cold boot", "Three ice cubes with frozen microchips float in a white and coffee spiral on a golden coaster."],
  ["spare/studio-seven-ten.webp", "Seven–ten", "Two pins stand at opposite corners of a polished lane under a neon starburst.", "center"],
  ["spare/loom-comet.svg", "Comet", "A marbled bowling ball streaks between two pins in a shower of meteor trails.", "spread", "#2f1432"],
  ["spare/noir-long-odds.webp", "Long odds", "A bowling ball lines up for a split in turquoise and coral light.", "spread", "#361a22"],
  ["spare/studio-twins.webp", "Twins", "A green and gold key and a cream and copper one ride the curves of five paper stripes."],
  ["spare/dusk-perigee.webp", "Perigee", "Two pins orbit a bowling-ball planet with rings of coral, turquoise and gold."],
  ["spare/foil-hot-swap.webp", "Hot swap", "A bowling ball and two USB-C pins collide in an arcade-style starburst."],
  ["dark-frames/last-exit.webp", "Last exit", "Copper hair parts around an upright Dabao wearing black shades. Each lens reflects the road into a sunset."],
  ["dark-frames/room-service.webp", "Room service", "Silver hair frames the board and a pair of black sunglasses, with a red carpet reflected in both lenses.", "spread", "#0d0b0f"],
  ["dark-frames/tailwind.webp", "Tailwind", "A windswept mane of ink and copper curls around a Dabao in striped shades against a vermilion sun.", "right-ink"],
  ["dark-frames/house-lights.webp", "House lights", "Neon blue and pink light catches the hair around a Dabao face. The sunglasses reflect two bowling lanes.", "right"],
].map(([src, name, alt, position = "left", mat], index) => ({
  src, name, alt, position, mat, index,
  series: src.split("/")[0],
  slug: src.split("/")[1].split(".")[0],
}));

const $ = (selector) => document.querySelector(selector);
const copy = {
  rug: [$("#headline").innerHTML, $("#deck").innerHTML],
  "white-russian": [
    "Take it <br><em>easy.</em>",
    "A little cream. A little coffee. <br class='wide'>A second factor you can hold.",
  ],
  spare: [
    "Register <br><em>a spare.</em>",
    "Add a second key to your account <br class='wide'>and keep it somewhere safe.",
  ],
  "dark-frames": [
    "Touch. <br><em>Sign in.</em>",
    "Your password is one factor. <br class='wide'>The other’s in your pocket.",
  ],
  tailwind: [
    "You’re the <br><em>Dude, man</em>",
    "Your password is one factor. <br class='wide'>The other’s in your pocket.",
  ],
};
const pad = (value) => String(value).padStart(2, "0");
// Existing browsers keep their shortlists across the display-name change.
const storageKey = "le-baoski.shortlist";
const saved = new Set();
try {
  const slugs = JSON.parse(localStorage.getItem(storageKey) ?? "[]");
  for (const piece of pieces) if (slugs.includes(piece.slug)) saved.add(piece.slug);
} catch {
  // A file:// preview may have no storage; picking still works within this page.
}

let filter = "all";
const cover = $("#art").getAttribute("src");
let current = pieces.find((p) => p.slug === location.hash.slice(1))
  ?? pieces.find((p) => p.src === cover) ?? pieces[0];
const prints = pieces.map((piece) => {
  const print = $("#print").content.firstElementChild.cloneNode(true);
  print.querySelector("img").src = piece.src;
  print.querySelector(".folio").textContent = pad(piece.index + 1);
  print.querySelector(".name").textContent = piece.name;
  const pick = print.querySelector(".pick");
  pick.setAttribute("aria-label", `Preview ${piece.name}: ${piece.alt}`);
  pick.addEventListener("click", () => {
    choose(piece);
    $("#preview").focus({ preventScroll: true });
    window.scrollTo(0, 0);
  });
  const like = print.querySelector(".like");
  like.setAttribute("aria-label", `Shortlist ${piece.name}`);
  like.addEventListener("click", () => toggleSave(piece));
  $("#prints").append(print);
  return print;
});

function selected(piece) {
  if (filter === "saved") return saved.has(piece.slug);
  return filter === "all" || piece.series === filter;
}

function refresh() {
  const visible = pieces.filter(selected);
  $("#empty").hidden = visible.length > 0;
  $("#prev").disabled = $("#next").disabled = visible.length < 2;
  $("#count").textContent = saved.size;
  $("#shortlist").setAttribute("aria-label", `Shortlist (${saved.size})`);
  $("#save").setAttribute("aria-pressed", saved.has(current.slug));
  $("#save span").textContent = saved.has(current.slug) ? "Saved" : "Save";
  for (const btn of document.querySelectorAll("[data-filter]")) {
    btn.setAttribute("aria-pressed", btn.dataset.filter === filter);
  }
  pieces.forEach((piece, i) => {
    prints[i].hidden = !selected(piece);
    prints[i].querySelector(".pick").setAttribute("aria-current", piece === current);
    prints[i].querySelector(".like").setAttribute("aria-pressed", saved.has(piece.slug));
  });
}

function present(piece) {
  current = piece;
  $("#art").src = piece.src;
  $("#original").href = piece.src;
  $("#art").alt = piece.alt;
  $("#preview").dataset.position = piece.position;
  $("#preview").dataset.series = piece.series;
  $("#preview").style.setProperty("--mat", piece.mat ?? "#182f29");
  [$("#headline").innerHTML, $("#deck").innerHTML] = copy[piece.slug] ?? copy[piece.series];
  for (const links of document.querySelectorAll(".takes")) {
    links.hidden = links.dataset.print !== piece.slug;
  }
  $("#title").textContent = piece.name;
  $("#number").textContent = `${pad(piece.index + 1)} / ${pad(pieces.length)}`;
  document.title = `${piece.name} · Da Baoski`;
  refresh();
}

// Each proof can be bookmarked without losing file:// support or adding a history entry per arrow.
function choose(piece) {
  present(piece);
  history.replaceState(null, "", `#${piece.slug}`);
}

function toggleSave(piece) {
  if (saved.has(piece.slug)) saved.delete(piece.slug);
  else saved.add(piece.slug);
  try {
    localStorage.setItem(storageKey, JSON.stringify([...saved]));
  } catch {
    // The in-memory shortlist remains available if persistence is disabled.
  }
  const moveFocus = filter === "saved" && prints[piece.index].contains(document.activeElement);
  setFilter(filter);
  if (moveFocus) {
    const next = $("#prints li:not([hidden]) .like") ?? $("#empty button");
    next.focus();
  }
}

function setFilter(value) {
  filter = value;
  const first = pieces.find(selected);
  if (first && !selected(current)) present(first);
  else refresh();
}

function advance(step) {
  const visible = pieces.filter(selected);
  if (visible.length < 2) return;
  choose(visible[(visible.indexOf(current) + step + visible.length) % visible.length]);
}

$("#browse").addEventListener("click", () => setFilter("all"));
$("#shortlist").addEventListener("click", () => setFilter("saved"));
$("#type").addEventListener("change", (e) => $("#preview").classList.toggle("clean", !e.target.checked));
$("#save").addEventListener("click", () => toggleSave(current));
$("#prev").addEventListener("click", () => advance(-1));
$("#next").addEventListener("click", () => advance(1));
$("#empty button").addEventListener("click", () => setFilter("all"));
for (const btn of document.querySelectorAll("[data-filter]")) {
  btn.addEventListener("click", () => setFilter(btn.dataset.filter));
}
document.addEventListener("keydown", (event) => {
  if (event.altKey || event.metaKey || event.ctrlKey || event.shiftKey) return;
  if (event.key === "ArrowLeft") advance(-1);
  if (event.key === "ArrowRight") advance(1);
});
window.addEventListener("hashchange", () => {
  const linked = pieces.find((p) => p.slug === location.hash.slice(1));
  if (linked) {
    filter = "all";
    present(linked);
    window.scrollTo(0, 0);
  }
});
present(current);
