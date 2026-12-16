#!/usr/bin/env python3
"""Build the Dabaoski press kit from editable SVGs. See README.md for the input list."""

from io import BytesIO
from pathlib import Path
import re
import subprocess
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

from PIL import Image


ROOT = Path(__file__).resolve().parent
DUDE = ROOT.parent / "personas" / "league" / "dude.svg"
INK = "#211927"
REVERSE = "#ffffff"
SIZES = (16, 32, 64, 128, 256, 512)
MARKS = ("day-trip", "counterpart", "side-spin", "kilim", "bao", "exchange", "last-call", "spare")
FLAT = {"counterpart", "side-spin", "exchange"}  # These have no overlapping colors.
READERS = {
    "using-a-key": "#006451",
    "building-sign-in": "#22539b",
    "building-a-key": "#8c410b",
    "checking-claims": "#704080",
}
WORD_WIDTHS = {"cruise": 520, "bus": 556, "masthead": 280}
LOCKUPS = {
    "cruise": (640, 128, "translate(144 4) scale(.9375)"),
    "bus": (640, 128, "translate(146 22) scale(.875)"),
    "masthead": (380, 88, "translate(96 3)"),
}


def tint(svg, color, description):
    svg = re.sub(r'fill="#[0-9a-fA-F]{6}"', f'fill="{color}"', svg)
    return svg.replace(", one ink</title>", "</title>").replace("</title>", f", {description}</title>")


def save(folder, name, svg):
    path = ROOT / folder / f"{name}.svg"
    path.write_text(svg, encoding="utf-8")
    return path


def png(source, name, width, folder=None):
    # Supersample once more than final size needs; resample premultiplied alpha
    # so dark fills don't get a white matte. Never scale an earlier PNG.
    scale = 4 if width <= 128 else 2
    data = subprocess.check_output(["resvg", "-w", str(width * scale), source, "-c"])
    image = Image.open(BytesIO(data)).convert("RGBA")
    height = round(image.height / scale)
    image = image.resize((width, height), Image.Resampling.LANCZOS)
    assert image.getchannel("A").getextrema() == (0, 255), (source, name, width)
    folder = (folder or source.parent) / "png"
    folder.mkdir(parents=True, exist_ok=True)
    image.save(folder / f"{name}-{width}.png", optimize=True)


def shapes(svg):
    return svg.split("</title>", 1)[1].split("</svg>", 1)[0].strip()


def lockup(mark, lettering, style, symbol_transform, reverse):
    width, height, position = LOCKUPS[style]
    color = ", reverse" if reverse else ""
    transform = f' transform="{symbol_transform}"' if symbol_transform else ""
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" role="img">
  <title>The Little Dabaoski — {style.title()} lockup{color}</title>
  <g id="symbol"{transform}>{shapes(mark)}</g>
  <g id="lettering" transform="{position}">{shapes(lettering)}</g>
</svg>
"""


def build_lockups(name, words, color, dark_stock, symbol_transform=""):
    for style, lettering in words.items():
        white = tint(lettering, REVERSE, "reverse")
        width = LOCKUPS[style][0]
        for suffix, symbol, letters in (("", color, lettering), ("-reverse", dark_stock, white)):
            artwork = lockup(symbol, letters, style, symbol_transform, bool(suffix))
            pair = save(name, f"{name}-{style}{suffix}", artwork)
            for size in (width, width * 2):
                png(pair, pair.stem, size)


def build_mark(name, words):
    folder = ROOT / name
    master = folder / f"{name}.svg"
    micro = folder / f"{name}-micro.svg"
    color = master.read_text()
    if name in FLAT:
        save(name, f"{name}-ink", tint(color, INK, "one ink"))
    ink = folder / f"{name}-ink.svg"
    mono = ink.read_text()
    reverse = save(name, f"{name}-reverse", tint(mono, REVERSE, "reverse"))
    for width in SIZES:
        png(micro if width < 64 else master, name, width)
        for single in (ink, reverse):
            png(single, single.stem, width)
    for label, accent in READERS.items():
        save(name, f"{name}-{label}", tint(mono, accent, label.replace("-", " ")))
    build_lockups(name, words, color, reverse.read_text())


def build_dude(words, masthead):
    folder = ROOT / "league-dude"
    for width in (128, 512):
        png(DUDE, "league-dude", width, folder)
    # The cream outline already separates the colored portrait from dark stock.
    portrait = DUDE.read_text()
    build_lockups(folder.name, words, portrait, portrait, "scale(.888888889)")
    build_lockups(folder.name, masthead, portrait, portrait, "translate(0 2) scale(.583333333)")


def pack():
    def add(kit, source, name):
        item = ZipInfo(f"dabaoski/{name}")
        item.external_attr = 0o100644 << 16
        kit.writestr(item, source.read_bytes(), compress_type=ZIP_DEFLATED)

    # Fixed order and timestamp make repeats byte-stable on the same toolchain.
    archive = ROOT / "dabaoski-logos.zip"
    with ZipFile(archive, "w") as kit:
        add(kit, DUDE, "league-dude/league-dude.svg")
        for folder in (*MARKS, "league-dude", "lettering"):
            for path in sorted((ROOT / folder).rglob("*")):
                if path.suffix in (".svg", ".png"):
                    add(kit, path, path.relative_to(ROOT))
    # Relative aliases share one payload and work from disk after a repo move.
    target = Path(archive.name)
    for name in ("da-baoski-logos.zip", "le-baoski-logos.zip"):
        alias = ROOT / name
        if alias.is_symlink() and alias.readlink() == target:
            continue
        alias.unlink(missing_ok=True)
        alias.symlink_to(target)


if __name__ == "__main__":
    words = {}
    for style, native in WORD_WIDTHS.items():
        master = ROOT / "lettering" / f"{style}.svg"
        words[style] = master.read_text()
        white = save("lettering", f"{style}-reverse", tint(words[style], REVERSE, "reverse"))
        for source in (master, white):
            for width in (native, native * 2):
                png(source, source.stem, width)
    masthead = {"masthead": words.pop("masthead")}
    for mark in MARKS:
        build_mark(mark, words)
    build_dude(words, masthead)
    pack()
