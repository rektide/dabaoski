#!/usr/bin/env python3
"""Build the le Baoski press kit from editable SVGs. See README.md for the input list."""

from io import BytesIO
from pathlib import Path
import re
import subprocess
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

from PIL import Image


ROOT = Path(__file__).resolve().parent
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


def tint(svg, color, description):
    svg = re.sub(r'fill="#[0-9a-fA-F]{6}"', f'fill="{color}"', svg)
    return svg.replace(", one ink</title>", "</title>").replace("</title>", f", {description}</title>")


def save(folder, name, svg):
    path = ROOT / folder / f"{name}.svg"
    path.write_text(svg, encoding="utf-8")
    return path


def png(source, name, width):
    # Supersample once more than final size needs; resample premultiplied alpha
    # so dark fills don't get a white matte. Never scale an earlier PNG.
    scale = 4 if width <= 128 else 2
    data = subprocess.check_output(["resvg", "-w", str(width * scale), source, "-c"])
    image = Image.open(BytesIO(data)).convert("RGBA")
    height = round(image.height / scale)
    image = image.resize((width, height), Image.Resampling.LANCZOS)
    assert image.getchannel("A").getextrema() == (0, 255), (source, name, width)
    folder = source.parent / "png"
    folder.mkdir(exist_ok=True)
    image.save(folder / f"{name}-{width}.png", optimize=True)


def shapes(svg):
    return svg.split("</title>", 1)[1].split("</svg>", 1)[0].strip()


def lockup(mark, lettering, style):
    # Both use a 5:1 canvas. The longer technical wordmark has a lower x-height.
    position = {"cruise": "translate(144 4) scale(.9375)", "bus": "translate(146 22) scale(.875)"}
    name = "le Baoski" if style == "cruise" else "le-baoski"
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 128" role="img">
  <title>{name} — {style.title()} lockup</title>
  <g id="symbol">{shapes(mark)}</g>
  <g id="lettering" transform="{position[style]}">{shapes(lettering)}</g>
</svg>
"""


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
    for style, lettering in words.items():
        for suffix, symbol, letters in (("", color, lettering), ("-reverse", mono, lettering)):
            artwork = lockup(symbol, letters, style)
            if suffix:
                artwork = tint(artwork, REVERSE, "reverse")
            pair = save(name, f"{name}-{style}{suffix}", artwork)
            for width in (640, 1280):
                png(pair, pair.stem, width)


def pack():
    # Fixed order and timestamp make repeats byte-stable on the same toolchain.
    with ZipFile(ROOT / "le-baoski-logos.zip", "w") as kit:
        for folder in (*MARKS, "lettering"):
            for path in sorted((ROOT / folder).rglob("*")):
                if path.suffix in (".svg", ".png"):
                    item = ZipInfo(f"le-baoski/{path.relative_to(ROOT)}")
                    item.external_attr = 0o100644 << 16
                    kit.writestr(item, path.read_bytes(), compress_type=ZIP_DEFLATED)


if __name__ == "__main__":
    words = {}
    for style, native in (("cruise", 520), ("bus", 556)):
        master = ROOT / "lettering" / f"{style}.svg"
        words[style] = master.read_text()
        white = save("lettering", f"{style}-reverse", tint(words[style], REVERSE, "reverse"))
        for source in (master, white):
            for width in (native, native * 2):
                png(source, source.stem, width)
    for mark in MARKS:
        build_mark(mark, words)
    pack()
