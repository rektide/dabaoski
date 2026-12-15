"""Pull a second ink treatment from the Tailwind print, keeping its paper grain."""

from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import binary_closing, gaussian_filter, label

HERE = Path(__file__).resolve().parent


def print_red():
    image = np.array(Image.open(HERE.parents[1] / "dark-frames/tailwind.webp"), dtype="f")
    r, g, b = image.transpose(2, 0, 1)
    assert r.shape == (1200, 2400)
    y, x = np.indices(r.shape, dtype="f")
    # Registration of the original sun. Separate the broad ochre background
    # from the individual foil strokes, then overprint the rim and disc.
    radius = np.hypot(x-680, y-571)
    straw = (r > 180) & (g > 105) & (r-b > 75)
    vermilion = (r > 145) & (r-g > 81) & (r-b > 99)
    exposed = straw | (vermilion & (radius < 542))
    islands, _ = label(binary_closing(exposed, iterations=2), output=np.int32)
    field = islands == islands[10, 2390]
    field[:2], field[-2:] = field[2], field[-3]
    field[:, :2], field[:, -2:] = field[:, 2:3], field[:, -3:-2]
    mask = gaussian_filter(field.astype("f"), .85)
    # The second impression runs dark toward the empty end of the paper.
    def mix(a, b, amount):
        t = np.clip(amount, 0, 1)[:, :, None]
        return (1-t)*np.asarray(a, dtype="f") + t*np.asarray(b, dtype="f")

    red = mix([199, 45, 32], [104, 13, 35], .6*x/2400 + .45*y/1200)
    # Break the field into dots toward the bottom, like a coarse second screen.
    screen = np.sin(.54*x+.14*y)*np.sin(.54*y-.14*x)
    grain = r - gaussian_filter(r, 3)
    red += (grain*1.45 - 19*np.clip((screen+y/1850-1.13)*5, 0, 1))[:, :, None]
    red = mix(red, [247, 161, 77], (4.8-abs(radius-535))*1.3)
    disc = mix([255, 210, 115], [238, 90, 39], (y-60)/420)
    disc += (grain*.9 + 4*screen)[:, :, None]
    red = mix(red, disc, (521.5-radius)*1.5)
    # Keep the green mask and the bright contacts distinct from the hair.
    base = image * np.array([1.06, .94, .94], dtype="f")
    base = mix(base, image, (g-r+35)/60)
    return Image.fromarray(mix(base, red, mask).clip(0, 255).astype("uint8"))


if __name__ == "__main__":
    print_red().save(HERE / "tailwind-red.webp", quality=91, method=6)
