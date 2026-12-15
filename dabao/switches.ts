#!/usr/bin/env node
// SPDX-License-Identifier: CERN-OHL-W-2.0
// Apply to dabao.sc. Replace just the visible tops of KiCad's TL3342 proxies.
const commands: { command: string; params: object }[] = [];
function add(command: string, params: object) {
  commands.push({ command, params });
}

add("parameters.add", {
  name: "switchClip", expression: "1.18 mm", favorite: true,
  comment: "Corner setback along each side of the switch shield, from the photo. Try 1.0–1.4 mm.",
});
const signs = [-1, 1];
for (const [ref, body, x, y] of [
  ["RESET", "SW_SPST_TL3342", 17.35, 0.025],
  ["PROG", "SW_SPST_TL3342 (2)", -9.2, -4],
] as const) {
  // Keep each switch's mounting feet and bottom housing, including their different rotations.
  add("solid.box", {
    name: `${ref} trim original cover`, targets: [body], operation: "cut",
    corner: [x - 3.5, y - 3.5, 2.25], length: 7, width: 7, height: 1,
  });
  for (const [layer, z, height, half, cut, roll] of [
    ["shield", 2.25, 0.185, 2.6, "switchClip", 0.06],
    ["crown", 2.435, 0.4, 2.1, "switchClip - 0.24 mm", 0.24],
  ] as const) {
    const name = `${ref} ${layer}`;
    add("solid.box", {
      name, body_name: name, operation: "new", length: 2 * half, width: 2 * half, height,
      corner: [x - half, y - half, z],
    });
    const corners = signs.flatMap((i) => signs.map((j) => [i, j]));
    add("solid.chamfer", {
      name: `${name} clips`, body: name, distance: cut,
      edges: corners.map(([i, j]) => [x + i * half, y + j * half, z + height / 2]),
    });
    // Picks are on the initial edges. SolidCraft tracks them when switchClip changes.
    const flat = half - (layer === "shield" ? 1.18 : 0.94);
    add("solid.fillet", {
      name: `${name} shoulders`, body: name, radius: layer === "shield" ? 0.16 : 0.33,
      edges: corners.flatMap(([i, j]) => [
        [x + i * half, y + j * flat, z + height / 2],
        [x + i * flat, y + j * half, z + height / 2],
      ]),
    });
    add("solid.fillet", {
      name: `${name} rolled lip`, body: name, radius: roll, edges: [[x + half, y, z + height]],
    });
    add("appearance.assign", {
      bodies: [name], color: layer === "shield" ? "#868380" : "#b4afa7",
      pbr: { metallic: 0.91, roughness: 0.26, dielectric_ior: 1.5 },
    });
  }
  const key = `${ref} plunger`;
  add("solid.cylinder", {
    name: key, body_name: key, operation: "new", base: [x, y, 2.835], diameter: 2, height: 0.3,
  });
  add("solid.fillet", {
    name: `${key} rim`, body: key, edges: [[x + 1, y, 3.135]], radius: 0.08,
  });
  add("appearance.assign", {
    bodies: [key], color: "#dca949", pbr: { metallic: 0.87, roughness: 0.29, dielectric_ior: 1.5 },
  });
  add("view.save", {
    name: `${ref} detail`, camera: { target: [x, y, 2.4], yaw: 0, pitch: Math.PI / 2, distance: 10 },
  });
}
console.log(JSON.stringify({ commands }));
