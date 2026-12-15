"""Dress the original sunset set with a White Russian on the record console."""

import argparse
from math import cos, sin, tau
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "carpet"))

from render import lamp, render
from room import box, cone, linear, mat, mesh


# Room units are metres. The glass profile is given in millimetres.
X, Y = -1.092, 1.589
WOOD = .584 + .039/2
BASE = WOOD + .008


def turned(name, profile, material, flutes=16):
    points, faces = [], []
    n = 192
    for i, (radius, height, depth) in enumerate(profile):
        for j in range(n):
            theta = tau*j/n
            r = .001*(radius + depth*cos(flutes*theta))
            points.append((X + r*cos(theta), Y + r*sin(theta), BASE + .001*height))
            if i:
                a, b = (i-1)*n+j, (i-1)*n+(j+1)%n
                faces.append((a, b, b+n, a+n))
    faces.extend((tuple(reversed(range(n))), tuple(range(len(points)-n, len(points)))))
    glass = mesh(name, points, faces, material)
    for face in glass.data.polygons:
        face.use_smooth = True
    return glass


def crystal(name, rough, ior):
    glass = mat(name, "f5fcff", rough)
    tree = glass.node_tree
    bs = tree.nodes["Principled BSDF"]
    bs.inputs["Transmission Weight"].default_value = 1
    bs.inputs["IOR"].default_value = ior
    # Let the lamp illuminate the milk through the tumbler without relying on
    # a lucky caustic from a glass that occupies a few dozen pixels in frame.
    light = tree.nodes.new("ShaderNodeLightPath")
    clear = tree.nodes.new("ShaderNodeBsdfTransparent")
    mix = tree.nodes.new("ShaderNodeMixShader")
    tree.links.new(light.outputs["Is Shadow Ray"], mix.inputs[0])
    tree.links.new(bs.outputs[0], mix.inputs[1])
    tree.links.new(clear.outputs[0], mix.inputs[2])
    tree.links.new(mix.outputs[0], tree.nodes["Material Output"].inputs["Surface"])
    return glass


def coffee():
    cream = mat("Cream falling through coffee", "efd8b9", .21)
    tree = cream.node_tree
    bs = tree.nodes["Principled BSDF"]
    bs.inputs["Coat Weight"].default_value = .23
    bs.inputs["Subsurface Weight"].default_value = .09
    bs.inputs["Subsurface Scale"].default_value = .003
    texture = tree.nodes.new("ShaderNodeTexCoord")
    xyz = tree.nodes.new("ShaderNodeSeparateXYZ")
    cloud = tree.nodes.new("ShaderNodeTexNoise")
    cloud.inputs["Scale"].default_value = 3.4
    cloud.inputs["Detail"].default_value = 4.5
    cloud.inputs["Distortion"].default_value = 1.45
    depth = tree.nodes.new("ShaderNodeMath")
    depth.operation = "MULTIPLY_ADD"
    depth.inputs[1].default_value = 1.8
    ramp = tree.nodes.new("ShaderNodeValToRGB")
    stops = ramp.color_ramp.elements
    stops[0].color = (*linear("2c0c08"), 1)
    stops[0].position = .48
    stops[1].color = (*linear("fff3d7"), 1)
    stops[1].position = .78
    for t, dye in [(.56, "662509"), (.635, "ae652f"), (.695, "dda671")]:
        stops.new(t).color = (*linear(dye), 1)
    # The density field spans roughly 0.5–2.3 before normalisation.
    normal = tree.nodes.new("ShaderNodeMath")
    normal.operation = "MULTIPLY"
    normal.inputs[1].default_value = .5
    tree.links.new(texture.outputs["Generated"], xyz.inputs[0])
    tree.links.new(texture.outputs["Generated"], cloud.inputs["Vector"])
    tree.links.new(cloud.outputs["Fac"], depth.inputs[0])
    tree.links.new(xyz.outputs["Z"], depth.inputs[2])
    tree.links.new(depth.outputs[0], normal.inputs[0])
    tree.links.new(normal.outputs[0], ramp.inputs[0])
    tree.links.new(ramp.outputs[0], bs.inputs["Base Color"])
    return cream


def dress(scene):
    scene.cycles.max_bounces = 11
    scene.cycles.transmission_bounces = 9
    scene.camera.data.dof.aperture_fstop = 2.8

    cone((X, Y, WOOD+.004), .116, .116, .008, mat("Leather coaster", "512119"))
    cone((X, Y, WOOD+.005), .117, .117, .002, mat("Gold tooling", "d9a457", .24, .82))
    turned("Rocks · fluted foot", [
        (48, 0, 0), (79, 0, 0), (82, 2, 1), (83, 5, 2),
        (83, 21, 3.5), (85, 65, 3), (87, 100, 1.7), (89, 130, 0),
        (92, 167, 0), (92, 169, 0), (91.5, 170.5, 0), (90, 171, 0),
        (88, 170.5, 0), (87, 168, 0), (86, 151, 0), (74, 31, 0),
        (72, 26, 0), (68, 23, 0), (55, 22, 0),
    ], crystal("Cut glass", .035, 1.51))
    turned("White Russian", [
        (54, 21.8, 0), (68, 22.8, 0), (72.3, 26, 0), (74.4, 31, 0),
        (85.6, 143, 0), (85.6, 146, 0), (83, 144, 0), (62, 144, 0),
    ], coffee())
    ice = crystal("Wet ice", .105, 1.31)
    for x, y, z, side, angle in [
        (-36, -19, 147, 56, (.19, -.31, -.26)),
        (25, 32, 155, 61, (-.33, .38, .76)),
        (31, -36, 139, 48, (.22, .13, -.46)),
        (-37, 37, 152, 44, (-.18, .26, .45)),
    ]:
        cube = box((X+x/1000, Y+y/1000, BASE+z/1000), (side/1000,)*3, ice, .006)
        cube.rotation_euler = angle

    # Reflections: warm left edge from the practical lamp and a long, softer
    # stripe from the window at camera right. No front-facing studio key.
    aim = (X, Y, BASE+.094)
    bounce = lamp("Silk shade · rim", (-1.32, 1.76, .88), aim, (1, .58, .28), 3.5, .14)
    bounce.data.shape = "RECTANGLE"
    bounce.data.size_y = .26
    fill = lamp("Window · reflection", (-.36, 1.03, 1.15), aim, (.87, .94, 1), 6, .13)
    fill.data.shape = "RECTANGLE"
    fill.data.size_y = .68


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--width", type=int, default=2240)
    parser.add_argument("--samples", type=int, default=28)
    parser.add_argument("--out", type=Path, default=HERE / "backdrop.webp")
    args = parser.parse_args()
    render(args.out, width=args.width, samples=args.samples, dress=dress)
