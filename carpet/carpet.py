"""Make a one-draw, Y-up glTF rug with welt, backing and knotted warp ends."""

import io
import json
import struct
from math import sin, cos, pi, exp
from pathlib import Path

import numpy as np
from PIL import Image

from weave import chart, wool

HERE = Path(__file__).resolve().parent
X, Z = 30.5, 19.9  # half extents, mm, exclusive of the fringe


def atlas():
    pattern = chart()
    cloth = wool(pattern)
    w, h = cloth.size
    # Extra UV island for linen, including the darker bound roots at the left.
    rng = np.random.default_rng(117)
    y, x = np.indices((96, w))
    dye = (.90+.08*np.cos((y+x*.18)*1.25)+rng.normal(0, .055, x.shape)
           -.24*np.exp(-x/280)+.05*np.sin(x*.43))
    strip = Image.fromarray(np.clip(dye[:, :, None]*[247, 218, 170], 0, 255).astype("uint8"))
    im = Image.new("RGB", (w, h+112))
    im.paste(cloth)
    im.paste(cloth.crop((0, h-1, w, h)).resize((w, 16)), (0, h))
    im.paste(strip, (0, h+16))
    jpeg = io.BytesIO()
    im.save(jpeg, format="JPEG", quality=83, subsampling=0, optimize=True)
    return pattern, jpeg.getvalue(), h/im.height


def sculpt(pattern, split):
    rng = np.random.default_rng(2839)
    pos, uv, faces = [], [], []

    def vertex(p, t):
        pos.append(p)
        uv.append(t)
        return len(pos)-1

    def quad(a, b, c, d):
        faces.extend(((a, b, c), (a, c, d)))

    # Keep the cloth's belly on the floor, let a couple corners turn up.
    def warp(x, z):
        return (x+.093*sin(.48*z+.12*x)+.046*cos(.92*z),
                z+.10*sin(.32*x+.23*z)+.038*cos(x*1.35),
                .52*exp(-((x+31)/4.3)**2-((z-20)/3.3)**2)
                +.28*exp(-((x-31)/5.1)**2-((z+20)/4.1)**2)
                +.10*(sin(x*.5+z*.22)*.5+.5)**2*exp((abs(z)-20)/2.5))

    def pile(u, v, x, z):
        # Small grouped tufts; a little extra loft in the undyed light knots.
        r, g, b = pattern.getpixel((round(u*(pattern.width-1)), round(v*(pattern.height-1))))
        return (.027*sin(1.6*x+.25*z)+.021*cos(.44*x-.81*z)+.017*sin(z*5.3+.33*x)
                +rng.uniform(-.031, .031)+.06*((r+g+b)/765-.4))

    nx, nz = 144, 94
    grid = np.empty((nz+1, nx+1), int)
    for row in range(nz+1):
        for col in range(nx+1):
            u, v = col/nx, row/nz
            x, z, lift = warp((2*u-1)*X, (2*v-1)*Z)
            y = lift+pile(u, v, x, z)
            if col in (0, nx) or row in (0, nz):
                y -= .066
            grid[row, col] = vertex((x, y, z), (.001+.998*u, (.001+.998*v)*split))
            if row and col:
                quad(grid[row-1, col-1], grid[row, col-1], grid[row, col], grid[row-1, col])

    # Roll the selvedge around a slimmer foundation, then close the reverse.
    edge = np.concatenate([grid[0, :-1], grid[:-1, -1], grid[-1, :0:-1], grid[:0:-1, 0]])
    prev = edge
    for offset, height in [(.114, -.166), (.127, -.38), (.04, -.51), (-.17, -.54)]:
        rim = []
        for p in edge:
            row, col = divmod(p, nx+1)
            u, v = col/nx, row/nz
            x, z, lift = warp((2*u-1)*(X+offset), (2*v-1)*(Z+offset))
            rim.append(vertex((x, height+lift, z), uv[p]))
        for j in range(len(rim)):
            quad(prev[j-1], prev[j], rim[j], rim[j-1])
        prev = rim
    center = vertex((0, -.54, 0), (.5, split*.5))
    for j in range(len(prev)):
        faces.append((prev[j-1], prev[j], center))

    def cord(points, radii, start, end, sides=5):
        # Smooth parallel tubes taper into pointed yarn ends. Use a consistent
        # frame relative to X; all these short cords run outwards from a hem.
        points = np.asarray(points)
        tangent = np.gradient(points, axis=0)
        tangent /= np.linalg.norm(tangent, axis=1)[:, None]
        n = np.cross(tangent, (0, 1, 0))
        n /= np.linalg.norm(n, axis=1)[:, None]
        b = np.cross(tangent, n)
        band = rng.uniform(.38, .84)
        phase = rng.uniform(0, 2*pi)
        rings = []
        for k, (point, r) in enumerate(zip(points, radii)):
            ring = []
            for j in range(sides):
                t = j/sides*2*pi+phase
                ring.append(vertex(point+r*(cos(t)*n[k]+sin(t)*b[k]),
                                   (start+(end-start)*k/(len(points)-1),
                                    split+(1-split)*(band+.12*sin(t)))))
            if rings:
                for j in range(sides):
                    quad(rings[-1][j-1], rings[-1][j], ring[j], ring[j-1])
            rings.append(ring)
        for j in range(2, sides):
            faces.append((rings[0][0], rings[0][j], rings[0][j-1]))
            faces.append((rings[-1][0], rings[-1][j-1], rings[-1][j]))

    for side in (-1, 1):
        for z0 in np.linspace(-Z+.21, Z-.21, 78):
            x, z, h = warp(side*X, z0)
            z += rng.uniform(-.043, .043)
            slope = .093*sin(2*z)+rng.uniform(-.068, .068)

            def p(t, dz=0, dy=0):
                return (x+side*t, -.394+h*max(0, 1-t/2.6)+dy, z+dz+t*slope)
            # A pinched knot followed by two or three free plies.
            cord([p(.02, 0, .064), p(.26), p(.41, 0, .05), p(.56)],
                 [.176, .12, .184, .104], .01, .23, 6)
            for q in (-1, 1, 0) if rng.random() < .46 else (-1, 1):
                length = rng.uniform(1.54, 2.48)+.14*sin(z*1.7)
                dz = q*rng.uniform(.066, .22)+rng.uniform(-.10, .10)
                cord([p(.44, .044*q), p(.84, .097*q, .039*q),
                      p(length*.77, dz, rng.uniform(-.047, .029)),
                      p(length, dz+rng.uniform(-.13, .13), rng.uniform(-.064, .052))],
                     [.094, .087, .08, .048], .21, rng.uniform(.61, .97), 4)

    verts, tex, tris = np.asarray(pos)/1000, np.asarray(uv), np.asarray(faces)
    a, b, c = verts[tris].transpose(1, 0, 2)
    normals = np.zeros_like(verts)
    cross = np.cross(b-a, c-a)
    assert np.all(cross[:nx*nz*2, 1] > 0)
    assert np.all(np.linalg.norm(cross, axis=1) > 0)
    for idx in tris.T:
        np.add.at(normals, idx, cross)
    normals /= np.linalg.norm(normals, axis=1)[:, None]
    assert np.isfinite(normals).all() and tex.min() >= 0 and tex.max() <= 1
    print(f"{len(verts):,} vertices, {len(tris):,} triangles; bounds (m):",
          verts.min(axis=0), verts.max(axis=0))
    return verts, normals, tex, tris


def build():
    pattern, jpeg, split = atlas()
    pos, normal, uv, tris = sculpt(pattern, split)
    blob = bytearray()
    views, accessors = [], []

    def view(data):
        views.append(dict(buffer=0, byteOffset=len(blob), byteLength=len(data)))
        blob.extend(data)
        blob.extend(b"\0"*(-len(blob) % 4))
        return len(views)-1

    for a, kind in [(pos, "VEC3"), (normal, "VEC3"), (uv, "VEC2"), (tris.ravel(), "SCALAR")]:
        idx = kind == "SCALAR"
        data = a.astype("<u4" if idx else "<f4")
        entry = dict(bufferView=view(data.tobytes()), type=kind, count=len(data),
                     componentType=5125 if idx else 5126)
        views[-1]["target"] = 34963 if idx else 34962
        if a is pos:
            entry.update(min=data.min(axis=0).tolist(), max=data.max(axis=0).tolist())
        accessors.append(entry)

    image = dict(bufferView=view(jpeg), mimeType="image/jpeg", name="Madder and flax")
    model = dict(
        asset=dict(version="2.0", generator="Da Baoski / carpet.py"),
        scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0, name="The rug")],
        meshes=[dict(primitives=[dict(attributes=dict(POSITION=0, NORMAL=1, TEXCOORD_0=2),
                                      indices=3, material=0, mode=4)])],
        materials=[dict(name="Sheared wool", pbrMetallicRoughness=dict(
            baseColorTexture=dict(index=0), metallicFactor=0, roughnessFactor=.93))],
        images=[image], samplers=[dict(magFilter=9729, minFilter=9729, wrapS=33071, wrapT=33071)],
        textures=[dict(source=0, sampler=0)], accessors=accessors,
        bufferViews=views, buffers=[dict(byteLength=len(blob))])
    header = json.dumps(model, separators=(",", ":")).encode()
    header += b" "*(-len(header) % 4)
    with (HERE/"carpet.glb").open("wb") as f:
        f.write(struct.pack("<4sIII4s", b"glTF", 2, 28+len(header)+len(blob), len(header), b"JSON"))
        f.write(header)
        f.write(struct.pack("<I4s", len(blob), b"BIN\0"))
        f.write(blob)


if __name__ == "__main__":
    build()
