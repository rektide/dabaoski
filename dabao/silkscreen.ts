#!/usr/bin/env node
// SPDX-License-Identifier: CERN-OHL-W-2.0
// Apply to switches.sc. Keep the ink in one removable component, separate from the PCB.
import { readFile } from "node:fs/promises";

const svg = await readFile(new URL("./baochip.svg", import.meta.url), "utf8");
const component = "Baochip silkscreen";
const outline = "Front logo outlines";
const ink = "White ink";
const bodies = Array.from({ length: 12 }, (_, index) => `Ink ${index + 1}`);

// F.SilkS footprint anchor (132.05, 91.6) becomes (11.6, 0.05) with USB-C at left.
// Local SVG +Y points right on the board; local +X points up.
const center = [11.6 + (-2.875219 + 2.786065) / 2, 0.05 + (-2.393788 + 2.454523) / 2];
const commands = [
  { command: "component.create", params: { name: component, activate: true } },
  { command: "sketch.create", params: { plane: "XY", name: outline, offset: 1.51 } },
  {
    command: "sketch.insert_svg",
    params: { text: svg, align: "center", at: center, width: 4.848311, angle: 90, fixed: true },
  },
  { command: "sketch.finish", params: {} },
  {
    command: "solid.extrude",
    params: { name: ink, sketch: outline, operation: "new", distance: 0.015, body_names: bodies },
  },
  {
    command: "appearance.assign",
    params: {
      bodies, color: "#fffdf4",
      pbr: { metallic: 0, roughness: 0.62, dielectric_ior: 1.5 },
    },
  },
  { command: "component.activate", params: { component: "root" } },
  {
    command: "view.save",
    params: {
      name: "Baochip detail",
      camera: { target: [...center, 1.52], yaw: -Math.PI / 2, pitch: Math.PI / 2, distance: 9 },
    },
  },
];
if (process.argv.includes("--preview")) {
  // Same orthographic camera as switches.webp: centre x = −0.59 mm, 46 mm across.
  const board = await readFile(new URL("./switches.webp", import.meta.url), "base64");
  const scale = 2400 / 46;
  const x = 1200 + (center[0] + 0.59) * scale;
  const y = 600 - center[1] * scale;
  console.log(`<svg xmlns="http://www.w3.org/2000/svg" width="2400" height="1200" viewBox="0 0 2400 1200">
  <title>Dabao v3c with Baochip silkscreen</title>
  <image id="board" width="2400" height="1200" href="data:image/webp;base64,${board}"/>
  <g id="silkscreen" transform="translate(${x} ${y}) rotate(-90) scale(${scale})">
    ${svg.replace('<svg ', '<svg x="-2.4241555" y="-2.830642" ').replaceAll('mm"', '"').trim()}
  </g>
</svg>`);
} else {
  console.log(JSON.stringify({ commands }));
}
