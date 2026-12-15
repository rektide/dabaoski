"""Render the unmodified GLB alone, or place it in a sunset interior."""

import argparse
import math
import tempfile
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector
from PIL import Image, ImageFilter

HERE = Path(__file__).resolve().parent


def lamp(name, location, aim, color, power, size):
    data = bpy.data.lights.new(name, type="AREA")
    data.energy, data.color, data.shape, data.size = power, color, "DISK", size
    light = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(light)
    light.location = location
    light.rotation_euler = (Vector(aim)-Vector(location)).to_track_quat("-Z", "Y").to_euler()
    return light


def finish(image):
    # Halation in the brightest areas, corner falloff, fine grain.
    rgb = np.array(image, dtype="f")
    y, x = np.indices(rgb.shape[:2], dtype="f")
    r = ((x/image.width-.5)**2+(y/image.height-.48)**2)
    glow = Image.fromarray(np.clip((rgb-134)*2, 0, 255).astype("uint8"))
    for radius, intensity in [(.004, .11), (.026, .21), (.075, .13)]:
        rgb += np.asarray(glow.filter(ImageFilter.GaussianBlur(image.width*radius)))*intensity
    rgb *= (1-.86*r[:, :, None])
    rgb += np.random.default_rng(71).normal(0, 1.48, (*r.shape, 1))
    return Image.fromarray(np.clip(rgb, 0, 255).astype("uint8"))


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("shot", choices=("proof", "backdrop"))
    cli.add_argument("--width", type=int)
    cli.add_argument("--samples", type=int)
    cli.add_argument("--out", type=Path)
    args = cli.parse_args()
    render(args.out or HERE/(args.shot+".webp"), proof=args.shot == "proof",
           width=args.width, samples=args.samples)


def render(out, *, proof=False, width=None, samples=None, dress=None):
    """Use the same camera and light rig for the bare room and dressed sets."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    s.render.threads_mode, s.render.threads = "FIXED", 12
    s.cycles.samples = samples or (12 if proof else 18)
    s.cycles.use_denoising = True
    s.cycles.max_bounces = 4
    s.render.resolution_x = width or (1800 if proof else 2240)
    s.render.resolution_y = round(s.render.resolution_x*(.59 if proof else .5))
    s.render.resolution_percentage = 100
    s.render.film_transparent = proof
    s.view_settings.view_transform = "AgX"
    s.view_settings.look = "AgX - High Contrast" if proof else "AgX - Medium High Contrast"
    s.view_settings.exposure = -.77 if proof else 0
    s.world = bpy.data.worlds.new("Air")
    s.world.color = (.19, .21, .27) if proof else (.045, .047, .068)
    bpy.ops.import_scene.gltf(filepath=str(HERE/"carpet.glb"))
    rug, = [obj for obj in s.objects if obj.type == "MESH"]
    assert len(rug.data.polygons) == 48916 and len(rug.data.uv_layers) == 1
    rug.scale = (43,)*3
    bpy.ops.object.camera_add()
    cam = s.camera = bpy.context.object
    if proof:
        cam.location = (1.34, -4.6, 4.28)
        cam.data.type = "ORTHO"
        cam.data.ortho_scale = 3.44
        aim = (0, 0, 0)
        lamp("Silk", (-1.7, -1.3, 3.3), aim, (1, .85, .68), 295, 2.5)
        lamp("Bounce", (1.7, .9, 2.2), aim, (.75, .86, 1), 92, 2.1)
        lamp("Rake", (.8, 2.6, .95), aim, (1, .68, .46), 118, 1.25)
    else:
        from room import interior
        rug.scale = (55,)*3
        rug.location = (.015, -.69, .0297)
        rug.rotation_mode = "XYZ"
        rug.rotation_euler.z = math.radians(-8)
        cam.location = (0, -3.22, .92)
        cam.data.lens = 35
        aim = (0, -.45, .333)
        cam.data.dof.use_dof = True
        cam.data.dof.focus_distance = 2.93
        cam.data.dof.aperture_fstop = .99
        interior(lamp)
        if dress:
            dress(s)
    cam.rotation_euler = (Vector(aim)-cam.location).to_track_quat("-Z", "Y").to_euler()
    with tempfile.TemporaryDirectory() as td:
        s.render.filepath = str(Path(td)/"frame.png")
        bpy.ops.render.render(write_still=True)
        with Image.open(s.render.filepath) as frame:
            if proof:
                assert frame.mode == "RGBA"
                image = frame
            else:
                image = finish(frame.convert("RGB"))
            image.save(out, quality=94 if proof else 91, method=6)


if __name__ == "__main__":
    main()
