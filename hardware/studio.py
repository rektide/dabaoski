#!/usr/bin/env -S uv run --script
# /// script
# requires-python = "==3.11.*"
# dependencies = ["bpy==4.5.4", "numpy==1.26.4", "pillow==13.0.0"]
# ///
"""Photograph the GLBs in Cycles. All studio and patina detail is procedural."""

import argparse
import os
from pathlib import Path
from math import radians

import bpy
from mathutils import Vector
from PIL import Image

HERE = Path(__file__).resolve().parent
SCRATCH = Path(os.environ["TMPDIR"]) / "lebaosite-hardware"
SCRATCH.mkdir(parents=True, exist_ok=True)


def light(name, position, width, height, energy, color):
    panel = bpy.data.lights.new(name, "AREA")
    panel.shape = "RECTANGLE"
    panel.size, panel.size_y = width, height
    panel.energy, panel.color = energy, color
    obj = bpy.data.objects.new(name, panel)
    bpy.context.scene.collection.objects.link(obj)
    obj.location = position
    obj.rotation_euler = (-obj.location).to_track_quat("-Z", "Y").to_euler()


def patina(material):
    """A faint uneven bloom, directional grain and fine polish scratches."""
    if material.name in ("Evergreen", "Well"):
        return
    graph = material.node_tree
    shader = next(n for n in graph.nodes if n.type == "BSDF_PRINCIPLED")
    color = shader.inputs["Base Color"]
    rough = shader.inputs["Roughness"]
    steel = material.name in ("Steel", "Gunmetal", "Satin alloy")

    def node(kind, *inputs):
        n = graph.nodes.new("ShaderNode" + kind)
        for socket, value in inputs:
            if isinstance(value, bpy.types.NodeSocket):
                graph.links.new(value, n.inputs[socket])
            else:
                n.inputs[socket].default_value = value
        return n

    pos = node("NewGeometry").outputs["Position"]
    grain = node("VectorMath", (0, pos), (1, (1, 1, 13)))
    grain.operation = "MULTIPLY"
    satin = node("TexNoise", ("Vector", grain.outputs[0]), ("Scale", 4),
                 ("Detail", 2), ("Roughness", .62)).outputs[0]
    bloom = node("TexNoise", ("Vector", pos), ("Scale", .58), ("Detail", 6),
                 ("Roughness", .68), ("Distortion", .38)).outputs[0]
    tint = node("ValToRGB", (0, bloom))
    base = list(color.default_value)
    dark, bright = tint.color_ramp.elements
    dark.position, bright.position = .28, .65
    dark.color = [k*v for k, v in zip(base, (.87, .89, .92, 1) if steel else (.69, .64, .62, 1))]
    bright.color = base
    graph.links.new(tint.outputs[0], color)
    polish = node("MapRange", (0, satin), ("To Min", rough.default_value-.12),
                  ("To Max", rough.default_value+.135))
    graph.links.new(polish.outputs[0], rough)
    bump = node("Bump", ("Height", satin), ("Strength", .23),
                ("Distance", .0018 if steel else .0032))
    graph.links.new(bump.outputs[0], shader.inputs["Normal"])


def render(name, size, samples, rear):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 6
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 10
    scene.render.resolution_percentage = 100
    scene.render.resolution_x = int(size*.8)
    scene.render.resolution_y = size
    scene.render.film_transparent = True
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"

    bpy.ops.import_scene.gltf(filepath=str(HERE / f"{name}.glb"), import_shading="NORMALS")
    model, = scene.objects
    assert model.type == "MESH" and not model.data.validate()
    model.scale = (1000,)*3
    for material in model.data.materials:
        patina(material)

    world = scene.world = bpy.data.worlds.new("Ivory cyc")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (.038, .044, .055, 1)
    light("Window", (-42, -31, 45), 28, 52, 57000, (1, .89, .73))
    light("Cool edge", (35, 24, 14), 12, 70, 70300, (.68, .83, 1))
    light("Tall strip", (39, -40, 8), 5, 58, 21700, (.90, .95, 1))
    light("Crown", (-6, 14, 53), 42, 10, 51900, (1, .94, .84))
    light("Burner", (-34, 9, -22), 9, 42, 27900, (1, .56, .27))
    light("Floor", (4, -19, -48), 52, 14, 9900, (.89, .93, 1))
    light("Bounce", (-37, -60, -12), 23, 68, 9000, (1, .96, .87))

    key = name == "skeleton-key"
    camera = bpy.data.cameras.new("Portrait")
    camera.sensor_fit = "VERTICAL"
    camera.lens = 72
    scene.camera = obj = bpy.data.objects.new("Camera", camera)
    scene.collection.objects.link(obj)
    direction = Vector((.425, 1 if rear else -1, .216 if key else .28)).normalized()
    obj.location = direction*(171 if key else 177)
    angle = (-direction).to_track_quat("-Z", "Y").to_euler()
    angle.rotate_axis("Z", radians(-9 if key else -5))
    obj.rotation_euler = angle

    path = SCRATCH / (name + ("-back" if rear else "") + ".png")
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    with Image.open(path) as src:
        l, t, r, b = src.getbbox()
        print(path, src.size, (l, t, r, b))
        assert l > 0 and t > 0 and r < src.width and b < src.height
        if not rear and size == 1800:
            src.save(HERE / f"{name}.webp", quality=96, method=6)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--size", type=int, default=1800)
    parser.add_argument("--samples", type=int, default=96)
    parser.add_argument("--rear", action="store_true")
    parser.add_argument("--model", choices=["skeleton-key", "padlock"])
    args = parser.parse_args()
    for asset in ([args.model] if args.model else ["skeleton-key", "padlock"]):
        render(asset, args.size, args.samples, args.rear)
