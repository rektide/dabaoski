#!/usr/bin/env node
// SPDX-License-Identifier: CERN-OHL-W-2.0
// Dabao v3c, adapted for presentation: see README.md for upstream and build commands.
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";

const commands: { command: string; params: object }[] = [];
function add(command: string, params: object) {
  commands.push({ command, params });
}

// The assembly has its own coordinate frame. Keep Z up, but place the receptacle
// at left and centre the outline like dabao-sideways-front.jpg.
const input = process.argv[2];
if (!input) throw new Error("Expected path to dabao_v3c.step");
const digest = createHash("sha256").update(await readFile(input)).digest("hex");
if (digest !== "1bd79f30396bebb16be4f4f438fca913ab273bbb050ebf32e917ce196561db1c") {
  throw new Error("The assembly revision changed. Check the placement, ball names and pad coordinates.");
}
add("file.insert_step", {
  path: resolve(input), name: "Dabao v3c", link: false, flatten: true,
  matrix: [0, -1, 0, -80, 1, 0, 0, -132, 0, 0, 1, 0],
});
// The STEP contains two copies at the same point. Leave the 71 physical balls.
add("solid.remove", { name: "Remove duplicate U1 ball", bodies: ["baochip0-es (3)"] });

const pcb = "dabao_v3c_PCB";
const chip = "baochip0-es";
type Point = number[];
function finish(targets: { bodies: string[] } | { faces: { body: string; point: Point }[] },
                color: string, metallic: number, roughness: number) {
  add("appearance.assign", { ...targets, color, pbr: { metallic, roughness, dielectric_ior: 1.5 } });
}
function coat(body: string, points: Point[], color: string, metal: number, roughness: number) {
  finish({ bodies: [body] }, color, metal, roughness);
  // STEP face colours have priority over the body default.
  finish({ faces: points.map((point) => ({ body, point })) }, color, metal, roughness);
}
coat(pcb, [[0, 0, 1.51], [0, 0, 0]], "#006441", 0.08, 0.42);
coat(chip, [[-1, 0.1, 2.055]], "#161822", 0.1, 0.52);

// U3 footprint: 16 columns on a 2.54 mm pitch, 1.02 mm bores and half-bores.
// The STEP contains the drilled 1.51 mm core, but omits the exposed pads.
add("parameters.add", {
  name: "landHeight", expression: "0.045 mm", favorite: true,
  comment: "Visual finish above/below the core; 0.035–0.055 mm. 0.045 gives a 1.6 mm overall stack.",
});
const gold: string[] = [];
const walls: { body: string; point: Point }[] = [];
for (const side of [-1, 1]) {
  const row = side === -1 ? "South" : "North";
  const pad = `${row} land 1`;
  add("solid.box", {
    name: `${row} contact`, body_name: pad, operation: "new",
    corner: [-19.98, side === -1 ? -10.5 : 8.04, 1.51],
    length: 1.7, width: 2.46, height: "landHeight",
  });
  for (const [y, label] of [[8.89, "bore"], [10.5, "castellation"]] as const) {
    add("solid.cylinder", {
      name: `${row} ${label}`, operation: "cut", targets: [pad],
      base: [-19.13, side * y, 1.45], diameter: 1.02, height: 0.2,
    });
    for (let i = 0; i < 16; i++) {
      walls.push({ body: pcb, point: [-19.13 + 2.54 * i, side * (y - 0.51), 0.755] });
    }
  }
  const copies = Array.from({ length: 31 }, (_, i) => `${row} land ${i + 2}`);
  add("solid.pattern.rectangular", {
    name: `${row} lands, both faces`, bodies: [pad], body_names: copies,
    dir1: [1, 0, 0], count1: 16, spacing1: 2.54,
    dir2: [0, 0, -1], count2: 2, spacing2: "1.51 mm + landHeight",
  });
  gold.push(pad, ...copies);
}
finish({ bodies: gold }, "#ecb45a", 0.83, 0.27);
finish({ faces: walls }, "#da9742", 0.77, 0.32);

// U5 is populated in the BOM and the photograph but absent from the STEP.
// Reconstruct its visible QFN body and terminal lands, not an internal die.
add("parameters.add", {
  name: "qfnHeight", expression: "0.55 mm", favorite: true,
  comment: "Illustrative U5 package height above terminals; 0.4–0.8 mm.",
});
const qfn = "U5 EMS4000";
const x = -8.89, y = 0.3;
add("solid.box", {
  name: "U5 package", body_name: qfn, operation: "new", corner: [x - 0.7, y - 0.9, 1.595],
  length: 1.4, width: 1.8, height: "qfnHeight",
});
add("solid.fillet", {
  name: "U5 moulded corners", body: qfn, radius: 0.08,
  edges: [-0.7, 0.7].flatMap((dx) => [-0.9, 0.9].map((dy) => [x + dx, y + dy, 1.8])),
});
finish({ bodies: [qfn] }, "#26242a", 0.04, 0.58);
const lands = [
  [-0.55, -0.2, 0.7, 0.2], [-0.6, 0.2, 0.6, 0.2],
  [-0.4, 0.8, 0.2, 0.6], [0, 0.8, 0.2, 0.6], [0.4, 0.8, 0.2, 0.6],
  [0.6, 0.2, 0.6, 0.2], [0.6, -0.2, 0.6, 0.2],
  [0.4, -0.8, 0.2, 0.6], [0, -0.8, 0.2, 0.6], [-0.4, -0.8, 0.2, 0.6],
];
const solder = lands.map(([dx, dy, length, width], i) => {
  const name = `U5 terminal ${i + 1}`;
  add("solid.box", {
    name, body_name: name, operation: "new", length, width, height: 0.085,
    corner: [x + dx - length / 2, y + dy - width / 2, 1.51],
  });
  return name;
});
finish({ bodies: solder }, "#c9c6ba", 0.78, 0.31);
for (const [name, yaw, pitch, distance] of [
  ["Photo", 0, Math.PI / 2, 31],
  ["Three quarter", 0.53, 0.82, 51],
  ["Socket", 1.14, 0.4, 48],
] as const) {
  add("view.save", { name, camera: { target: [-0.59, 0, 1.05], yaw, pitch, distance } });
}
add("view.apply", { view: "Three quarter" });
console.log(JSON.stringify({ commands }));
