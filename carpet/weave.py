"""Draw a counted-knot carpet, then light the individual sheared wool tips."""

from math import cos, sin, pi

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import gaussian_filter

W, H = 501, 327
indigo, blue, teal, green, sage = "#191d31", "#284360", "#126064", "#183e42", "#69a7a1"
claret, red, rust, pink = "#702134", "#ad3029", "#e05b2f", "#ef9472"
gold, flax, cream, black = "#dc9736", "#e8bb75", "#fae1b6", "#2d1723"
both = (-1, 1)


def chart():
    # Work in knots relative to the centre. A turning square, a branching
    # flower and a stepped corner are all reflected, never resampled.
    image = Image.new("RGB", (W, H), red)
    d = ImageDraw.Draw(image)

    def pt(x, y):
        return round(x)+W//2, round(y)+H//2

    def path(points, c, width=1):
        d.line([pt(*p) for p in points], c, width, joint="curve")

    def poly(points, c, outline=None):
        d.polygon([pt(*p) for p in points], fill=c, outline=outline)

    def kite(x, y, r, c):
        poly([(x-r, y), (x, y-r), (x+r, y), (x, y+r)], c)

    def flower(x, y, r, a, b, c):
        for k, color in [(r, a), (r-1, b)]:
            poly([(x+k*cos(i*pi/8)*(1 if i%2 == 0 else .59),
                   y+k*sin(i*pi/8)*(1 if i%2 == 0 else .59)) for i in range(16)], color)
        kite(x, y, round(r*.4), a)
        kite(x, y, max(0, round(r*.4)-1), c)
        if r > 6:
            kite(x, y, 1, a)

    def mirrored(points):
        return [(x*i, y*j) for i, j in [(1, 1), (-1, 1), (-1, -1), (1, -1)]
                for x, y in (points if i*j == 1 else points[::-1])]

    def blossom(x, y, i, j, a, b, c):
        # Split palmette with two curling shoulders.
        def at(points):
            return [(x+i*u, y+j*v) for u, v in points]
        for q in both:
            poly(at([(q*u, v) for u, v in [(0, -11), (5, -6), (5, -3), (10, -6),
                 (10, 1), (6, 6), (2, 6), (0, 9)]]), b, a)
            path(at([(q*8, -2), (q*8, 0), (q*5, 4), (0, 4)]), c)
            kite(x+i*q*7, y-j*7, 1, c)
        kite(x, y-j, 5, a)
        kite(x, y-j, 3, c)
        kite(x, y-j, 1, b)

    # Spandrels: dark stepped corners emerging from the madder.
    for i in both:
        for j in both:
            def local(points):
                return [(i*x, j*y) for x, y in points]
            for k, color in [(0, indigo), (2, cream), (6, black), (8, teal),
                             (11, indigo), (25, gold), (26, claret), (28, red)]:
                poly(local([(x+k, y+k) for x, y in [(111, 130), (111, 112),
                     (128, 97), (141, 97), (141, 90), (150, 81), (151, 70),
                     (169, 70), (180, 59), (180, 47), (201, 26), (220, 26),
                     (220, 130)]]), color)
            for x, y in [(137, 108), (154, 97), (163, 84), (181, 80), (192, 66), (198, 49)]:
                flower(i*x, j*y, 6, black, flax, rust)
            flower(193*i, 107*j, 17, indigo, cream, teal)
            flower(193*i, 107*j, 9, indigo, rust, flax)

            # Angular stems with bifurcations in the open field.
            for points in [
                [(0, 111), (28, 111), (40, 99), (68, 99), (94, 73), (121, 73),
                 (148, 46), (148, 11), (159, 0)],
                [(32, 107), (32, 83), (45, 70), (86, 70), (102, 54), (133, 54)],
                [(64, 99), (78, 113), (101, 113), (121, 93), (121, 73)],
                [(77, 88), (69, 80), (56, 80), (48, 88)],
                [(114, 54), (114, 40), (127, 27), (160, 27), (179, 8), (179, 0)],
                [(148, 46), (162, 46), (173, 35), (188, 35), (202, 21)],
                [(81, 60), (81, 45), (95, 31), (115, 31), (123, 23), (123, 7)],
                [(15, 80), (15, 90), (26, 101)], [(47, 99), (47, 114)],
                [(101, 113), (101, 89), (88, 76)], [(138, 58), (138, 67)],
            ]:
                path(local(points), indigo, 3)
                path(local(points), gold)
            for x, y, q in [(21, 107, -1), (56, 97, -1), (79, 110, -1), (101, 100, 1),
                            (87, 80, 1), (110, 72, -1), (124, 61, 1), (106, 52, 1),
                            (145, 38, -1), (158, 44, -1), (138, 25, -1), (181, 33, -1),
                            (82, 54, 1), (97, 30, 1), (159, 25, 1), (182, 13, 1),
                            (35, 94, 1), (68, 69, 1)]:
                poly(local([(x, y), (x+q, y-5), (x+q*7, y-9), (x+q*6, y-3)]), sage, indigo)
            for x, y in [(48, 113), (62, 81), (83, 99), (110, 85), (123, 74),
                         (138, 66), (162, 52), (172, 35), (184, 25), (158, 14),
                         (127, 27), (105, 42), (21, 96), (93, 57), (194, 9)]:
                flower(x*i, y*j, 6, indigo, pink if x%2 else cream, gold)
            for x, y, q, c in [(44, 86, 1, cream), (87, 91, -1, teal),
                               (67, 107, -1, sage), (117, 49, 1, cream),
                               (146, 47, 1, teal), (29, 72, 1, teal),
                               (180, 11, 1, cream)]:
                blossom(x*i, y*j, i, j*q, indigo, c, gold if c != cream else rust)
            for x, y in [(13, 106), (28, 112), (56, 71), (74, 91), (95, 106),
                         (130, 39), (140, 12), (162, 34), (170, 19), (106, 62),
                         (111, 21), (97, 81), (191, 28), (39, 104), (154, 59)]:
                kite(x*i, y*j, 3, indigo)
                kite(x*i, y*j, 1, flax)

    for i in both:
        # Pendants at the tips of the medallion.
        for size, c in [(31, indigo), (29, gold), (27, indigo), (23, teal),
                        (19, indigo), (16, cream), (14, claret)]:
            poly([(i*(134+x*size), y*size) for x, y in mirrored(
                [(0, .74), (.27, .5), (.48, .5), (.48, .33), (.8, .33), (1, 0)])], c)
        flower(134*i, 0, 10, indigo, flax, teal)
        flower(162*i, 0, 7, black, rust, cream)
        blossom(0, i*103, 1, -i, indigo, teal, gold)

    # Serrated eight-point medallion: the ivory outline keeps its shape
    # at thumbnail scale. The inner dial repeats its shape at half size.
    for size, c in [(108, black), (106, flax), (103, indigo), (100, cream),
                    (90, claret), (88, gold), (85, indigo), (67, teal),
                    (65, sage), (63, indigo), (60, teal), (56, black),
                    (54, flax), (51, claret), (48, red), (38, claret)]:
        poly([(x*size/100, y*size/100) for x, y in mirrored(
            [(0, 92), (17, 75), (17, 66), (28, 55), (39, 55), (56, 65),
             (56, 47), (65, 47), (65, 31), (76, 20), (85, 20), (105, 0)])], c)
    for i in both:
        for j in both:
            def local(points):
                return [(x*i, y*j) for x, y in points]
            path(local([(0, 64), (8, 56), (8, 49), (23, 34), (39, 34),
                        (39, 27), (56, 10), (64, 10), (74, 0)]), flax, 2)
            for x, y in [(10, 52), (23, 38), (43, 24), (59, 10), (38, 40),
                         (51, 32), (13, 66), (74, 10)]:
                kite(i*x, j*y, 4, claret)
                kite(i*x, j*y, 2, sage if y%3 else cream)
            for x, y in [(10, 74), (22, 56), (35, 46), (51, 52), (59, 37),
                         (70, 22), (86, 14), (97, 4), (6, 84), (48, 46)]:
                kite(i*x, j*y, 2, claret)
            blossom(45*i, 36*j, i, -j, black, rust, flax)
            flower(29*i, 27*j, 7, black, cream, gold)
            flower(16*i, 17*j, 6, black, gold, teal)
        blossom(0, i*57, 1, i, black, cream, rust)
        flower(i*67, 0, 12, black, cream, rust)
        for t in [23, 32, 40]:
            kite(i*t, 0, 4, indigo)
            kite(i*t, 0, 2, gold)
            kite(0, i*t, 4, indigo)
            kite(0, i*t, 2, cream)
    flower(0, 0, 25, black, cream, teal)
    flower(0, 0, 17, black, indigo, rust)
    flower(0, 0, 11, black, gold, teal)

    # Guard stripes, reciprocating tooth bands, rosettes and a wave vine.
    for k, c in [(0, claret), (2, gold), (3, indigo), (4, red), (6, indigo),
                 (7, flax), (12, indigo), (13, red), (15, cream), (16, indigo),
                 (36, flax), (37, claret), (40, indigo), (41, cream), (46, indigo),
                 (47, gold), (48, claret)]:
        d.rectangle((k, k, W-1-k, H-1-k), outline=c, width={16: 20, 48: 1}.get(k, 6))
    for swap, along, across in [(False, W//2, H//2), (True, H//2, W//2)]:
        for i in both:
            def edge(t, n):
                a, b = t, i*(across-n)
                return (b, a) if swap else (a, b)
            for t in range(-along+4, along-2, 4):
                kite(*edge(t, 4), 1, pink)
            for n in (9, 43):
                for t in range(-((along-n)//6)*6, along-n+1, 6):
                    kite(*edge(t, n), 2, teal if t%12 else claret)
                    kite(*edge(t, n), 0, gold)
                    kite(*edge(t+3, n), 0, red)
            count = 10 if not swap else 6
            step = (along-26)/count
            for k in range(-count, count):
                t = k*step
                q = 1 if k%2 else -1
                path([edge(t+step*x, 26+q*y) for x, y in
                      [(0, 0), (.33, 6), (.67, 6), (1, 0)]], gold, 2)
                x, y = edge(t+step/2, 26-q*3)
                flower(x, y, 5, black, sage if q > 0 else pink, cream)
                kite(*edge(t+step/2, 26+q*6), 2, rust)
                if k > -count:
                    flower(*edge(t, 26), 10, black, rust if k%2 else flax, cream if k%2 else teal)
    for i in both:
        for j in both:
            flower(i*224, j*137, 12, black, cream, rust)
            flower(i*224, j*137, 7, black, teal, flax)
    return image


def wool(image):
    # Work oversampled so a broken strand can cross a knot boundary without
    # aliasing. Dye baths vary by weft row; wool fibres lean together in tufts.
    rng = np.random.default_rng(106)
    s = 8
    h, w = H*s, W*s

    def noise(sx=1, sy=None):
        a = rng.standard_normal((round(h/(sy or sx)), round(w/sx)), dtype="f")
        return np.asarray(Image.fromarray(a).resize((w, h), Image.Resampling.BICUBIC))

    y, x = np.indices((h, w), dtype="f")
    u = (x+.5+noise(99)*2.3+noise(25)*.77+noise(4)*.55+noise()*.52)/s
    v = (y+.5+noise(153)*2.2+noise(23)*.98+noise(5)*.59+noise()*.66)/s
    dye = np.array(image, dtype="f")
    dye *= 1+rng.normal(0, .084, (H, W, 1))+rng.normal(0, .044, (H, 1, 1))
    yarn = dye[np.clip(v.astype(int), 0, H-1), np.clip(u.astype(int), 0, W-1)]
    nap = abs(np.sin(u*pi))**.38 * abs(np.sin(v*pi))**.48
    light = (.805+.28*nap+.07*np.sin(v*2*pi)+.052*noise(34, 12)
             +.05*noise(4)+.08*noise(1, 3)+.067*noise())
    yarn = gaussian_filter(yarn, (.66, .66, 0))*light[:, :, None]
    return Image.fromarray(np.clip(yarn, 0, 255).astype("uint8")).resize(
        (W*5, H*5), Image.Resampling.LANCZOS)
