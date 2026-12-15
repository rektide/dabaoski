"""The backdrop set. Dimensions here are room metres, not model metres."""

from math import pi, sin, cos
from random import Random

import bpy
from mathutils import Matrix, Vector


def linear(rgb):
    return tuple((int(rgb[i:i+2], 16)/255)**2.2 for i in (0, 2, 4))


def mat(name, color, rough=.56, metal=0, glow=0, grain=None):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nodes, link = m.node_tree.nodes, m.node_tree.links.new
    bs = nodes.get("Principled BSDF")
    bs.inputs["Base Color"].default_value = (*linear(color), 1)
    bs.inputs["Roughness"].default_value = rough
    bs.inputs["Metallic"].default_value = metal
    if glow:
        bs.inputs["Emission Color"].default_value = (*linear(color), 1)
        bs.inputs["Emission Strength"].default_value = glow
    if grain:
        coord = nodes.new("ShaderNodeTexCoord")
        stretch = nodes.new("ShaderNodeVectorMath")
        stretch.operation = "MULTIPLY"
        stretch.inputs[1].default_value = grain
        link(coord.outputs["Generated"], stretch.inputs[0])
        noise = nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = 1
        noise.inputs["Detail"].default_value = 5
        noise.inputs["Roughness"].default_value = .58
        noise.inputs["Distortion"].default_value = .33
        link(stretch.outputs[0], noise.inputs[0])
        ramp = nodes.new("ShaderNodeValToRGB")
        for stop, intensity, where in zip(ramp.color_ramp.elements, [.27, 1.33], [.28, .72]):
            stop.position = where
            stop.color = (*[i*intensity for i in linear(color)], 1)
        link(noise.outputs[0], ramp.inputs[0])
        link(ramp.outputs[0], bs.inputs["Base Color"])
        bump = nodes.new("ShaderNodeBump")
        bump.inputs["Distance"].default_value = .003
        bump.inputs["Strength"].default_value = .22
        link(noise.outputs[0], bump.inputs["Height"])
        link(bump.outputs[0], bs.inputs["Normal"])
    return m


def finish(m, bevel=0):
    o = bpy.context.object
    o.data.materials.append(m)
    if bevel:
        b = o.modifiers.new("Radius", "BEVEL")
        b.width, b.segments = bevel, 6
        b.harden_normals = True
        o.modifiers.new("Planar normals", "WEIGHTED_NORMAL")
    return o


def box(center, size, m, bevel=.003):
    bpy.ops.mesh.primitive_cube_add(size=1, location=center)
    ob = bpy.context.object
    ob.data.transform(Matrix.Diagonal((*size, 1)))
    return finish(m, bevel)


def cone(center, r1, r2, h, m):
    bpy.ops.mesh.primitive_cone_add(vertices=48, radius1=r1, radius2=r2, depth=h, location=center)
    return finish(m)


def mesh(name, verts, faces, m):
    data = bpy.data.meshes.new(name)
    data.from_pydata(verts, [], faces)
    data.materials.append(m)
    obj = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(obj)
    return obj


def plant(x, y, base, scale, rng, leaf):
    # Arched paired leaflets, some turned nearly edge-on to the window.
    verts, faces = [], []
    root = Vector((x, y, base))
    for j in range(17):
        angle = j*2.4
        radial = Vector((cos(angle), sin(angle), 0))*scale
        across = Vector((-sin(angle), cos(angle), 0))*scale
        L = rng.uniform(.37, .91)
        h = 1.4-L+rng.random()*.38

        def point(t):
            return root+radial*(L*t**1.44)+Vector((0, 0, scale*h*(1.87*t-t*t)))

        prev = len(verts)
        for k in range(32):
            t = k/31
            p = point(t)
            verts.extend([p-.005*across, p+.005*across])
            i = prev+2*k
            if k:
                faces.append((i-2, i-1, i+1, i))
        for k in range(21):
            t = .32+k*.032
            p = point(t)
            for side in (-1, 1):
                w = (.56+sin((t-.25)*pi*1.31))*rng.uniform(.81, 1.12)
                vec = (.15*radial+side*.11*across)*w
                up = Vector((0, 0, scale*rng.uniform(.015, .075)))
                tip = p+vec-Vector((0, 0, scale*rng.uniform(.05, .23)*w))
                idx = len(verts)
                verts.extend((p, p+vec*.46+up-.015*radial, p+vec*.49+up+.017*radial, tip))
                faces.extend([(idx, idx+1, idx+2), (idx+1, idx+3, idx+2)])
    mesh("Parlour palm", verts, faces, leaf)


def cushion(location, fabric, stripes):
    # Puffed panels pinched at the seam, with a band woven into the front.
    verts, faces = [], []
    n = 48
    for sign in (-1, 1):
        for j in range(n+1):
            for i in range(n+1):
                x, z = 2*i/n-1, 2*j/n-1
                inflation = ((1-x*x)*(1-z*z))**.56
                fold = .009*(sin(33*x+4*z)*z**4+cos(29*z-2*x)*x**4)
                verts.append((.216*x*(1+.09*z**6), sign*(.005+.108*inflation+fold),
                              .215*z*(1+.085*x**6)))
                k = len(verts)-1
                if i*j:
                    faces.append((k-n-2, k-n-1, k, k-1)[::-sign])
    cushion = mesh("Woven bolster", verts, faces, fabric)
    cushion.location = location
    cushion.rotation_euler = (-.35, -.266, -.092)
    for m in stripes:
        cushion.data.materials.append(m)
    for f in cushion.data.polygons:
        f.use_smooth = True
        row = f.index//n % n
        if row in (14, 16, 30, 32):
            f.material_index = 1
        if 18 <= row < 20 or 27 <= row < 29:
            f.material_index = 2
        if 21 <= row < 26:
            f.material_index = 3


def interior(lamp):
    rng = Random(76)
    dark = mat("Espresso", "2d1a19")
    brass = mat("Aged brass", "d8a653", .27, .83)
    timber = mat("Teak", "955132", .36, grain=(3, 4, 27))
    walnut = mat("Walnut veneer", "6f3625", .46, grain=(12, 2, 4))
    wall = mat("Paneling", "6e412b", .5, grain=(24, 1, 7))
    leaf = mat("Palm", "355123")
    boards = [mat("Waxed oak", color, .36, grain=(22, 3, 1))
              for color in ["a5623e", "995c38", "b16c48", "985434", "ab6641", "945135"]]
    box((0, 0, -.043), (8, 8, .055), dark)
    for i in range(-19, 20):
        y = -2.5-rng.random()*1.5
        while y < 2.55:
            length = rng.uniform(1.18, 2.30)
            box((i*.162, y+length/2, -.009), (.1614, length-.001, .018), rng.choice(boards), .001)
            y += length
    box((0, 2.55, 1.5), (7, .12, 3), dark)
    for j in range(-13, 14):
        box((j*.239, 2.469, 1.5), (.235, .04, 3), wall, .002)
    box((0, 2.44, .072), (7, .105, .144), walnut, .009)
    box((0, 2.42, .152), (7, .086, .016), timber)
    box((0, 2.387, .022), (7, .035, .04), dark, .008)
    box((-3, 0, 1.5), (.12, 6, 3), walnut)

    # Low record console; the right door slides back over the record shelf.
    cx, cy = -1.695, 1.72
    for x in (cx-.68, cx+.68):
        for y in (cy-.169, cy+.169):
            cone((x, y, .097), .018, .036, .194, walnut)
            cone((x, y, .022), .018, .021, .044, brass)
    box((cx, cy, .38), (1.69, .46, .414), dark, .012)
    for z in (.185, .584):
        box((cx, cy, z), (1.76, .518, .039), timber, .006)
    for x in (cx-.843, cx-.13, cx+.843):
        box((x, cy, .385), (.036, .508, .375), timber)
    box((cx+.374, cy-.25, .385), (.856, .04, .358), walnut)
    for i in range(43):
        box((cx-.044+i*.02, cy-.275, .385), (.011, .018, .345), timber)
    box((cx+.66, cy-.298, .39), (.135, .026, .016), brass)
    wax = [mat("Spine", c) for c in ("b05a36", "723527", "a98961", "eed9a8", "252127", "35424a")]
    for i in range(49):
        box((cx-.80+i*.012, cy-.091+rng.random()*.02, .367), (.011, .344, .318+rng.random()*.023),
            rng.choice(wax), .0007).rotation_euler.y = .055
    for j in range(5):
        box((-1.99, cy-.03, .62+j*.026), (.37, .284, .025), wax[(3+j)%6]).rotation_euler.z = rng.uniform(-.2, .2)
    lx, ly = -1.49, 1.72
    cone((lx, ly, .625), .125, .114, .042, brass)
    ceramic = mat("Raku", "8c391d", .19, .34)
    bpy.ops.mesh.primitive_uv_sphere_add(location=(lx, ly, .706))
    finish(ceramic).scale = (.114, .114, .103)
    cone((lx, ly, .798), .057, .025, .105, ceramic)
    cone((lx, ly, .858), .025, .025, .084, brass)
    silk = mat("Lit silk", "ff9c42", glow=4.2)
    for k in range(72):
        angle = k*pi/36
        shade = cone((lx+.178*cos(angle), ly+.178*sin(angle), .974), .023, .016, .222, silk)
        shade.rotation_euler = (sin(angle)*.14, -cos(angle)*.14, angle)
    for z, radius in [(.863, .219), (1.085, .178)]:
        cone((lx, ly, z), radius, radius, .009, brass)
    lamp("Reading light", (lx, ly-.093, .862), (lx, ly-.22, .32), (1, .45, .17), 6, .31)
    lamp("Wall bounce", (lx, ly+.17, 1.02), (lx, 2.5, .89), (1, .38, .105), 38, .36)

    # Right window and lounge chair. Tucked outside the live object's outline.
    room_objects = set(bpy.context.scene.objects)
    velvet = mat("Olive velvet", "626342", .78)
    velvet.node_tree.nodes.get("Principled BSDF").inputs["Sheen Weight"].default_value = .27
    for x in (1.217, 2.027):
        for y in (.91, 1.52):
            cone((x, y, .107), .022, .044, .214, walnut)
    box((1.62, 1.24, .231), (1.03, .828, .114), timber, .033)
    box((1.62, 1.24, .337), (1.07, .88, .18), velvet, .082)
    box((1.62, 1.13, .459), (.84, .73, .152), velvet, .07)
    box((1.62, 1.58, .67), (.985, .233, .686), velvet, .116).rotation_euler.x = -.17
    for x in (1.174, 2.066):
        box((x, 1.245, .501), (.213, .936, .447), velvet, .106)
    throw = mat("Ochre chenille", "d7913d", .81, grain=(18, 2, 4))
    cushion((1.505, 1.245, .737), throw, (wax[1], wax[3], wax[0]))
    pivot = Vector((1.62, 1.24, 0))
    turn = Matrix.Rotation(-.269, 4, "Z")
    bpy.context.view_layer.update()
    for piece in set(bpy.context.scene.objects)-room_objects:
        piece.matrix_world = Matrix.Translation(pivot) @ turn @ Matrix.Translation(-pivot) @ piece.matrix_world
    cone((2.24, .36, .223), .149, .212, .446, walnut)
    plant(2.24, .36, .42, 1.29, rng, leaf)
    plant(2.29, 1.94, .2, 1.89, rng, leaf)

    # A raking shaft of late sun through louvers, softened by skylight.
    box((2.94, 0, .154), (.18, 6, .308), walnut)
    for j in range(12):
        box((2.94, j*.484-2.2, 1.43), (.162, .182, 2.86), timber)
    for j in range(8):
        box((2.94, .3, .62+j*.171), (.085, 5.9, .035), timber)
    sun = bpy.data.lights.new("Golden hour", "SUN")
    sun.energy, sun.angle, sun.color = 21, .027, (1, .67, .38)
    source = bpy.data.objects.new("Golden hour", sun)
    bpy.context.collection.objects.link(source)
    source.rotation_euler = Vector((-1, -.58, -.446)).to_track_quat("-Z", "Y").to_euler()
    lamp("Sky", (2.49, -.4, 2.46), (0, -.5, 0), (1, .809, .633), 107, 2.65)
    lamp("High window", (2.42, 1.93, 1.68), (1.53, 1.08, .72), (1, .72, .35), 84, .6)
    lamp("Cool bounce", (-2, -2.36, 2.9), (0, 0, 0), (.65, .74, 1), 34, 3)
