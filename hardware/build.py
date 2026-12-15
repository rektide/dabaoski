#!/usr/bin/env -S uv run --script
# /// script
# requires-python = "==3.11.*"
# dependencies = ["numpy==1.26.4", "shapely==2.2.0"]
# ///
"""The hotel key and the night safe. Draw in millimetres on XY; +Z faces the lens."""

import json
import struct
from collections import defaultdict
from math import cos, pi, sin
from pathlib import Path

import numpy as np
import shapely as shp
from shapely import Point, Polygon, box, union_all

HERE = Path(__file__).resolve().parent

# Linear reflectances. Distinguish bright cut edges, rolled stock, rubbed recesses
# and blackened grooves even in viewers with no support for procedural textures.
METALS = {
    "Rolled brass": ((.74, .403, .122), .91, .31),
    "Burnished": ((.96, .654, .272), .94, .224),
    "Antique": ((.435, .191, .044), .86, .352),
    "Umber": ((.157, .065, .021), .81, .38),
    "Oxide": ((.026, .053, .043), .64, .405),
    "Evergreen": ((.009, .093, .071), .39, .21),
    "Steel": ((.64, .707, .79), .97, .205),
    "Gunmetal": ((.152, .183, .211), .91, .285),
    "Well": ((.006, .004, .003), .12, .52),
}
BRASS, LIGHT, AGED, BROWN, OXIDE, GREEN, STEEL, GREY, BLACK = METALS


def unit(v):
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


class Model:
    """Closed shells share vertices throughout, including across material seams."""

    def __init__(self, name):
        self.name = name
        self.vertices = []
        self.groups = defaultdict(list)
        self.parts = 0

    def ring(self, xyz, normals):
        start = len(self.vertices)
        self.vertices.extend(np.column_stack((xyz, normals)))
        return list(range(start, len(self.vertices)))

    def join(self, a, b, material):
        n = max(len(a), len(b))
        for i in range(n):
            j = (i+1) % n
            if len(a) > 1:
                self.groups[material].append((a[i], a[j], b[j % len(b)]))
            if len(b) > 1:
                self.groups[material].append((a[i % len(a)], b[j], b[i]))

    def plate(self, shape, depth, bevel, face=BRASS, side=AGED, lip=LIGHT,
              z=0, steps=4, trim=()):
        """Fillet both rims of a pierced blank. Trim = extra insets on each face."""
        assert shape.is_valid
        self.parts += 1
        poly = shp.orient_polygons(shape)
        section = [(0, depth/2-bevel, side)]
        for i in range(1, steps+1):
            a = i*pi/(2*steps)
            section.append((bevel*(1-cos(a)), depth/2-bevel*(1-sin(a)), lip))
        section.extend((bevel+offset, depth/2+rise, mat) for offset, rise, mat in trim)
        profile = [(x, -h, section[i+1][2] if i+1 < len(section) else face)
                   for i, (x, h, _) in reversed(list(enumerate(section)))] + section
        normals = profile_normals([(-x, h, mat) for x, h, mat in profile])
        loops, caps = [], {}
        for loop in (poly.exterior, *poly.interiors):
            xy = np.array(loop.coords[:-1])
            edges = unit(xy - np.roll(xy, 1, axis=0))
            right = edges[:, ::-1] * [1, -1]
            outward = unit(right + np.roll(right, -1, axis=0))
            offset = outward / (outward*right).sum(axis=1, keepdims=True)
            for i, ((inset, h, material), (nr, nz)) in enumerate(zip(profile, normals)):
                contour = xy - offset*inset
                ring = self.ring(np.column_stack((contour, np.full(len(xy), z+h))),
                                 np.column_stack((outward*nr, np.full(len(xy), nz))))
                if i:
                    self.join(prev, ring, material)
                else:
                    first = ring
                prev = ring
            loops.append(contour)
            caps.update({tuple(p): (a, b) for p, a, b in zip(contour, first, prev)})
        end = Polygon(loops[0], loops[1:])
        assert end.is_valid, shp.is_valid_reason(end)
        for tri in shp.constrained_delaunay_triangles(end).geoms:
            pts = [caps[p] for p in shp.orient_polygons(tri).exterior.coords[:-1]]
            self.groups[face].extend((tuple(p[1] for p in pts), tuple(p[0] for p in pts[::-1])))

    def turn(self, profile, x=0, y=0, z=0, axis="y", count=48, slope=None):
        """Revolve (radius, height, finish of incoming segment) about Y or Z."""
        self.parts += 1
        theta = np.arange(count)*2*pi/count
        circle = np.column_stack((np.cos(theta), -np.sin(theta)))
        for i, ((r, h, mat), (nr, nh)) in enumerate(zip(profile, profile_normals(profile))):
            radial = circle if r else circle[:1]
            xyz = np.insert(radial*r, 1, h, axis=1)
            norm = np.insert(radial*nr, 1, nh, axis=1)
            if axis == "z":
                xyz, norm = [v[:, [0, 2, 1]]*[1, -1, 1] for v in (xyz, norm)]
                if slope is not None:
                    # Seat a small fitting flush on a sloping surface.
                    xyz[:, 2] += xyz[:, :2] @ slope
                    norm[:, :2] -= norm[:, 2:] * slope
                    norm = unit(norm)
            ring = self.ring(xyz + [x, y, z], norm)
            if i:
                self.join(prev, ring, mat)
            prev = ring

    def save(self):
        v = np.array(self.vertices)
        v[:, :3] -= (v[:, :3].max(axis=0) + v[:, :3].min(axis=0))/2
        v[:, :3] *= .001
        v = v.astype("<f4")
        verify(v, np.concatenate(list(self.groups.values())), self.parts)
        # One mesh, material-local vertex streams: no empty scene objects or transforms.
        blob = bytearray()
        views, accessors, primitives, materials = [], [], [], []

        def accessor(data, attr):
            blob.extend(b"\0" * (-len(blob) % 4))
            item = dict(bufferView=len(views), componentType=5126 if attr else 5123,
                        count=len(data), type="VEC3" if attr else "SCALAR")
            if attr == "POSITION":
                item.update(min=data.min(axis=0).tolist(), max=data.max(axis=0).tolist())
            views.append(dict(buffer=0, byteOffset=len(blob), byteLength=data.nbytes,
                              target=34962 if attr else 34963))
            blob.extend(data.tobytes())
            accessors.append(item)
            return len(accessors)-1

        for i, (mat, faces) in enumerate(self.groups.items()):
            color, metal, rough = METALS[mat]
            materials.append(dict(name=mat, pbrMetallicRoughness=dict(
                baseColorFactor=[*color, 1], metallicFactor=metal, roughnessFactor=rough)))
            ids, indices = np.unique(np.ravel(faces), return_inverse=True)
            assert len(ids) <= 65535
            attributes = dict(POSITION=accessor(v[ids, :3], "POSITION"),
                              NORMAL=accessor(v[ids, 3:], "NORMAL"))
            primitives.append(dict(attributes=attributes, material=i, mode=4,
                                   indices=accessor(indices.astype("<u2"), None)))
        doc = dict(asset=dict(version="2.0", generator="le Baoski / hardware"),
                   scene=0, scenes=[dict(nodes=[0])], nodes=[dict(name=self.name, mesh=0)],
                   meshes=[dict(name=self.name, primitives=primitives)],
                   materials=materials, buffers=[dict(byteLength=len(blob))],
                   bufferViews=views, accessors=accessors)
        js = json.dumps(doc, separators=(",", ":")).encode()
        js += b" " * (-len(js) % 4)
        blob.extend(b"\0" * (-len(blob) % 4))
        data = (struct.pack("<4sIII4s", b"glTF", 2, 28+len(js)+len(blob), len(js), b"JSON")
                + js + struct.pack("<I4s", len(blob), b"BIN\0") + blob)
        (HERE / f"{self.name}.glb").write_bytes(data)
        print(self.name, len(data), "bytes,", len(primitives), "materials")


def verify(v, triangles, expected_parts):
    """Check final float32 geometry, before splitting shared edges by material."""
    p, n = v[:, :3].astype(float), v[:, 3:]
    assert np.allclose(np.linalg.norm(n, axis=1), 1)
    assert len(np.unique(p, axis=0)) == len(p)
    a, b, c = p[triangles].transpose(1, 0, 2)
    cross = np.cross(b-a, c-a)
    assert np.all((cross*n[triangles].sum(axis=1)).sum(axis=1) > 0)
    edges = {}
    for i, (a0, b0, c0) in enumerate(triangles):
        for edge in ((a0, b0), (b0, c0), (c0, a0)):
            assert edge not in edges
            edges[edge] = i
    neighbors = defaultdict(list)
    for (u, w), i in edges.items():
        neighbors[i].append(edges[w, u])
    components = 0
    while neighbors:
        pending = [next(iter(neighbors))]
        connected = []
        while pending:
            i = pending.pop()
            if i in neighbors:
                connected.append(i)
                pending.extend(neighbors.pop(i))
        assert (a[connected]*cross[connected]).sum() > 0
        components += 1
    assert components == expected_parts
    print(components, "closed parts,", len(triangles), "triangles,", np.ptp(p, axis=0), "m")


def profile_normals(profile):
    # Average unit tangents so a long flat does not overwhelm a tiny rolled lip.
    tangent = unit(np.diff([row[:2] for row in profile], axis=0))
    normal = unit((tangent[:-1] + tangent[1:])[:, ::-1] * [1, -1])
    return np.vstack(([0, -1], normal, [0, 1]))


def circle(x, y, radius, n=16):
    return Point(x, y).buffer(radius, quad_segs=n)


def round_edges(shape, r, n=6):
    # Round reentrant corners first, then convex ones.
    return (shape.buffer(r, quad_segs=n).buffer(-2*r, quad_segs=n)
            .buffer(r, quad_segs=n).simplify(.006))


def skeleton_key():
    m = Model("skeleton-key")
    lobes = [(0, 19.65, 5.35, 3.05), (-5.05, 14.25, 4.7, 2.5), (5.05, 14.25, 4.7, 2.5)]
    neck = Polygon([(-1.75, 7.84), (1.75, 7.84), (2.15, 9.5), (5, 12),
                    (0, 19), (-5, 12), (-2.15, 9.5)])
    bow = union_all([neck, *(circle(x, y, r, 20) for x, y, r, _ in lobes)])
    bow = bow.buffer(1.12).buffer(-1.12).simplify(.006)
    bow -= union_all([circle(x, y + (.19 if x == 0 else 0), r) for x, y, _, r in lobes])
    m.plate(bow, 2.78, .59, side=AGED, trim=[
        (.085, 0, BRASS), (.166, -.068, BROWN), (.246, -.068, OXIDE), (.314, 0, AGED)])
    # Enamel in a turned bezel on both sides of the bow.
    bezel = [(0, 1.31, AGED), (1.87, 1.31, AGED), (1.95, 1.45, BROWN),
             (1.93, 1.56, AGED), (1.72, 1.66, LIGHT), (1.61, 1.79, BRASS),
             (1.52, 1.82, LIGHT), (1.42, 1.78, LIGHT), (1.34, 1.67, OXIDE),
             (1.25, 1.69, OXIDE), (1.12, 1.81, GREEN), (.9, 1.89, GREEN),
             (.5, 1.96, GREEN), (0, 1.985, GREEN)]
    m.turn(bezel, y=14.04, axis="z")
    m.turn(mirror(bezel), y=14.04, axis="z")

    # Tubular pin, steps at the bit, and a short sequence of turned beads
    # and coves where the bow meets the tapered shaft.
    m.turn([
        (0, -21.8, BLACK), (.91, -21.8, BLACK), (.98, -21.95, BLACK),
        (.98, -24.85, BROWN), (1.05, -24.97, AGED), (1.17, -25, LIGHT),
        (1.5, -25, BRASS), (1.64, -24.96, LIGHT), (1.73, -24.86, LIGHT),
        (1.76, -24.73, BRASS), (1.76, -24.45, BRASS), (1.66, -24.32, AGED),
        (1.66, -13.62, BRASS), (1.85, -13.50, AGED), (1.94, -13.37, LIGHT),
        (1.94, -13.12, LIGHT), (1.82, -12.98, BRASS), (1.65, -12.91, BROWN),
        (1.65, -12.67, OXIDE), (1.72, -12.60, AGED), (1.72, -12.36, BRASS),
        (1.57, -12.24, LIGHT), (1.53, -11.96, BRASS), (1.71, 1.16, BRASS),
        (1.76, 1.47, AGED), (2.03, 1.59, LIGHT), (2.06, 1.74, LIGHT),
        (2.02, 1.89, BRASS), (1.83, 1.98, AGED), (1.83, 2.26, OXIDE),
        (1.92, 2.34, BROWN), (2.11, 2.40, LIGHT), (2.2, 2.56, LIGHT),
        (2.14, 2.73, BRASS), (1.9, 2.82, AGED), (1.85, 3.02, BROWN),
        (1.89, 3.41, AGED), (2.15, 3.86, BRASS), (2.61, 4.38, BRASS),
        (2.86, 4.79, BRASS), (2.94, 5.10, LIGHT), (2.91, 5.37, LIGHT),
        (2.76, 5.61, BRASS), (2.47, 5.86, BRASS), (2.03, 6.07, AGED),
        (1.98, 6.2, BROWN), (1.94, 6.44, OXIDE), (1.99, 6.67, OXIDE),
        (2.28, 6.74, BROWN), (2.49, 6.85, LIGHT), (2.53, 7.05, LIGHT),
        (2.43, 7.23, BRASS), (2.22, 7.34, AGED), (2.23, 7.59, BROWN),
        (2.52, 7.69, BRASS), (2.64, 7.84, LIGHT), (2.64, 8.13, LIGHT),
        (2.52, 8.31, BRASS), (2.34, 8.39, AGED), (0, 8.39, AGED)])

    bit = Polygon([(1.12, -14.17), (4.22, -14.17), (4.22, -15.92),
                   (5.64, -15.92), (5.64, -14.17), (8.57, -14.17), (8.57, -17.36),
                   (6.67, -17.36), (6.67, -18.68), (8.12, -18.68), (8.12, -20.24),
                   (5.3, -20.24), (5.3, -21.63), (8.57, -21.63), (8.57, -23.79),
                   (3.36, -23.79), (3.36, -22.16), (1.12, -22.16)])
    bit -= box(2.83, -20.44, 4.11, -17.3)
    m.plate(round_edges(bit, .36), 2.08, .254, side=AGED, steps=3)
    m.save()


def mirror(profile):
    return [(r, -h, profile[(i+1) % len(profile)][2])
            for i, (r, h, _) in reversed(list(enumerate(profile)))]


def shackle(m):
    m.parts += 1
    around = np.arange(40)*2*pi/40
    sweep = [(0, 2.3), *((a, 8.9) for a in np.linspace(0, pi, 49)), (pi, 2.3)]
    for i, (a, h) in enumerate(sweep):
        center = np.array([7.9*cos(a), h + 7.9*sin(a), 0])
        n = np.column_stack((np.cos(around)*cos(a), np.cos(around)*sin(a), -np.sin(around)))
        ring = m.ring(center + 2.2*n, n)
        if i:
            m.join(prev, ring, STEEL)
        if i == 0 or i == len(sweep)-1:
            # Ends seat inside the shackle shoes.
            cap = m.ring([center], [[0, -1, 0]])
            m.join(cap, ring, GREY) if not i else m.join(ring, cap, GREY)
        prev = ring
    for x in (-7.9, 7.9):
        m.turn([(0, 1.94, GREY), (2.91, 1.94, GREY), (2.94, 2.15, BROWN),
                (2.89, 2.34, BRASS), (2.72, 2.43, LIGHT), (2.60, 2.46, GREY),
                (2.58, 2.68, GREY), (2.49, 2.76, STEEL), (2.32, 2.76, GREY),
                (2.26, 2.68, OXIDE), (0, 2.68, OXIDE)], x=x)


def padlock():
    m = Model("padlock")
    shackle(m)
    yc = -8.5
    body = box(-10.25, -15.5, 10.25, -1.5).buffer(3.5, quad_segs=12)
    m.plate(body, 10.4, 1.55, side=BRASS, steps=7, trim=[
        (.27, 0, BRASS), (.36, -.092, AGED), (.42, -.126, BROWN),
        (.56, -.126, OXIDE), (.64, -.05, BROWN), (.71, .003, LIGHT),
        (.85, .025, LIGHT), (.97, 0, BRASS)])

    # Two inset rings, a shadow gap, then the dark floor beneath the pierced cap.
    m.turn([(0, 5.08, BROWN), (6.32, 5.08, BROWN), (6.35, 5.24, BROWN),
            (6.31, 5.34, AGED), (6.15, 5.45, LIGHT), (6.04, 5.47, LIGHT),
            (5.92, 5.43, BRASS), (5.81, 5.34, BROWN), (5.74, 5.32, OXIDE),
            (5.36, 5.32, OXIDE), (5.21, 5.58, BROWN), (5.08, 5.7, LIGHT),
            (4.91, 5.74, LIGHT), (4.72, 5.73, AGED), (4.5, 5.45, BLACK),
            (0, 5.32, BLACK)], y=yc, axis="z", count=88)
    hole = circle(0, yc+1.17, 1.68, 18) | Polygon([
        (-.68, yc+.4), (.68, yc+.4), (1.38, yc-3.02), (-1.38, yc-3.02)])
    disc = circle(0, yc, 4.88, 22) - round_edges(hole, .28)
    m.plate(disc, .75, .195, face=AGED, side=BROWN, lip=LIGHT, z=5.82, steps=3)

    for s in (-1, 1):
        # Splayed Deco rays either side of the boss.
        for i in (-1, 0, 1):
            start, stop = 6.67-.23*abs(i), 10.71-1.12*abs(i)
            h = yc+1.32*i
            blade = Polygon([(s*start, h+.32), (s*stop, h+.158),
                             (s*stop, h-.158), (s*start, h-.32)])
            m.plate(round_edges(blade, .125, 4), .22, .075, face=BROWN,
                    side=AGED, lip=LIGHT, z=5.244, steps=2)
        for y in (yc-6.83, yc+6.83):
            pin = [(0, 5.1, AGED), (.89, 5.1, AGED), (.89, 5.24, BROWN),
                   (.82, 5.3, AGED), (.745, 5.29, OXIDE), (.715, 5.35, GREY),
                   (.61, 5.49, STEEL), (.45, 5.58, STEEL), (.25, 5.63, STEEL),
                   (0, 5.65, STEEL)]
            for profile in (pin, mirror(pin)):
                m.turn(profile, x=s*10.1, y=y, axis="z", count=24)

    # Rear enamel button: a wink at the bowling mark.
    m.turn(mirror([(0, 5.1, BROWN), (5.55, 5.1, BROWN), (5.52, 5.26, AGED),
                   (5.41, 5.37, LIGHT), (5.3, 5.4, LIGHT), (5.12, 5.36, BRASS),
                   (5.03, 5.24, BROWN), (4.9, 5.24, OXIDE), (4.76, 5.36, GREEN),
                   (4.45, 5.50, GREEN), (3.72, 5.66, GREEN), (2.7, 5.82, GREEN),
                   (1.4, 5.9, GREEN), (0, 5.93, GREEN)]), y=yc, axis="z", count=80)
    for x, y in ((.03, 2.73), (1.74, 1.84), (-.08, .74)):
        h = 5.93-.017*(x*x+y*y)
        m.turn(mirror([(0, h-.13, BROWN), (.67, h-.13, BROWN), (.65, h+.05, BRASS),
                       (.56, h+.09, LIGHT), (.49, h+.07, AGED), (.44, h+.026, OXIDE),
                       (0, h+.026, BLACK)]), y=yc+y, x=x, axis="z", count=24,
               slope=(.034*x, .034*y))
    m.save()


if __name__ == "__main__":
    skeleton_key()
    padlock()
