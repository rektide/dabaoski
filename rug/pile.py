"""Light the Dabao carpet chart, and lift its three borders as one repeat."""

from math import lcm, pi
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

HERE = Path(__file__).parent


def selvedge(chart):
    # Pinpricks, alternating flowers and double diamonds have different repeats.
    # Take a common starting column clear of both corner turns.
    bands = [(0, 6, 6), (6, 21, 34), (21, 35, 8)]
    width = lcm(*(period for _, _, period in bands))
    knots = np.asarray(chart)
    stripes = []
    for top, bottom, period in bands:
        sample = knots[top:bottom, 64:64+period]
        stripes.append(np.tile(sample, (1, width//period, 1)))
    return Image.fromarray(np.vstack(stripes))


def wool(chart, repeat=False):
    # Each chart pixel is a knot. Let fibres lean into the next knot; wrap
    # the displacements and dye field at the long seam of the narrow strip.
    rng = np.random.default_rng(71)
    s = 8
    w, h = chart.width*s, chart.height*s
    mode = ("nearest", "wrap" if repeat else "nearest")

    def noise(scale):
        grain = rng.standard_normal((round(h/scale), round(w/scale)), dtype="f")
        if repeat:
            grain = np.tile(grain, (1, 3))
        image = Image.fromarray(grain).resize((w*(3 if repeat else 1), h), Image.Resampling.BICUBIC)
        return np.asarray(image)[:, w:2*w] if repeat else np.asarray(image)

    y, x = np.indices((h, w), dtype="f")
    x = (x+.5+1.7*noise(82)+.87*noise(16)+.44*noise(4)+.52*noise(1))/s
    y = (y+.5+2*noise(106)+.95*noise(13)+.5*noise(4)+.64*noise(1))/s
    dye = np.array(chart, dtype="f")
    dye *= 1+rng.normal(0, .096, (*dye.shape[:2], 1))+rng.normal(0, .045, (chart.height, 1, 1))
    col = np.floor(x).astype(int)
    pile = dye[np.clip(y.astype(int), 0, chart.height-1),
               col % chart.width if repeat else np.clip(col, 0, chart.width-1)]
    nap = abs(np.sin(x*pi))**.45 * abs(np.sin(y*pi))**.29
    light = .82+.26*nap+.05*noise(21)+.055*noise(4)+.085*noise(1)
    lit = gaussian_filter(pile, (.7, .7, 0), mode=(*mode, "nearest"))*light[:, :, None]
    pixels = 3 if repeat else 4
    return Image.fromarray(np.clip(lit, 0, 255).astype("uint8")).resize(
        (chart.width*pixels, chart.height*pixels), Image.Resampling.LANCZOS)


if __name__ == "__main__":
    with Image.open(HERE / "pile-chart.png") as source:
        chart = source.convert("RGB")
    wool(chart).save(HERE / "pile.webp", quality=82, method=6)
    wool(selvedge(chart), repeat=True).save(HERE / "selvedge.webp", quality=82, method=6)
