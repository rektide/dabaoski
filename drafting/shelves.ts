type Link = [label: string, path: string];

export const xousDiagrams = "xous-diagrams/index.html";

export const editions: Link[] = [
	["Tailwind A · poster", "tailwind/index.html"],
	["Tailwind B · record sleeve", "tailwind/side-b.html"],
];

export const technicalDiagrams: Link[] = [
	["Pinout · the inbox in context", "pinout/waiting.html#A4"],
	["Compare the services and their messages", "diagrams/index.html#pair=A1,A2&ink=wool"],
	["Browse the diagram book", "diagrams/index.html"],
	["Dabao v3c · presence contacts", "dabao/presence.svg"],
];

export const proofs: Link[] = [
	["Persona proof · League and Raster at actual sizes", "personas/index.html"],
	["Logo book · site masthead", "logos/index.html#identity"],
	["Logo book · symbols", "logos/index.html#marks"],
	["Logo book · Cruise and Bus lettering", "logos/index.html#lettering"],
	["Logo book · reader colors", "logos/index.html#readers"],
	["Logo book · download the Dabaoski art kit", "logos/dabaoski-logos.zip"],
];

export const liveViews: Link[] = [
	["Dabao turntable · orbit, socket and silkscreen", "use-gpu/index.html"],
	["Full cycle · brass key → Dabao → silver lock", "use-gpu/scenes/index.html#cycle"],
	["The room · key", "use-gpu/scenes/index.html?prop=key#room"],
	["The room · padlock", "use-gpu/scenes/index.html?prop=lock#room"],
	["Wall to wall · key", "use-gpu/scenes/index.html?prop=key#floor"],
	["Wall to wall · padlock", "use-gpu/scenes/index.html?prop=lock#floor"],
	["Magic carpet · key", "use-gpu/scenes/index.html?prop=key#mini"],
	["Magic carpet · padlock", "use-gpu/scenes/index.html?prop=lock#mini"],
];

export const workingArt: [string, Link[]][] = [
	["Dabao and turntable stills", [
		["Angle render", "dabao/angle.webp"],
		["Overhead · unlettered", "dabao/switches.webp"],
		["Overhead · with silkscreen", "dabao/branded.svg"],
		["Switch comparison", "dabao/switch-comparison.webp"],
		["Turntable · board still", "use-gpu/stills/board.webp"],
		["Turntable · USB-C still", "use-gpu/stills/socket.webp"],
		["Turntable · silkscreen detail", "use-gpu/stills/ink.webp"],
		["Branded Dabao · GLB", "dabao/branded.glb"],
		["Branded Dabao · SolidCraft source", "dabao/branded.sc"],
		["Dabao · Blender studio", "dabao/studio.blend"],
	]],
	["Scene stills, props and textures", [
		["Full cycle · contact image", "use-gpu/scenes/cycle.webp"],
		["The room · finished still", "use-gpu/scenes/room.webp"],
		["Wall to wall · finished still", "use-gpu/scenes/floor.webp"],
		["Magic carpet · finished still", "use-gpu/scenes/mini.webp"],
		["Sunset room · empty backdrop", "carpet/backdrop.webp"],
		["Dabao rug · bare wool", "rug/pile.webp"],
		["Dabao rug · continuous border", "rug/selvedge.webp"],
		["Carpet · cutout", "carpet/proof.webp"],
		["Carpet · GLB", "carpet/carpet.glb"],
		["Skeleton key · portrait", "hardware/skeleton-key.webp"],
		["Skeleton key · GLB", "hardware/skeleton-key.glb"],
		["Padlock · portrait", "hardware/padlock.webp"],
		["Padlock · GLB", "hardware/padlock.glb"],
		["Last exit · layered Dark frames source", "dark-frames/source/last-exit.svg"],
		["Twins · Blender source", "spare/studio-twins.blend"],
		["Tailwind · paper grain", "tailwind/grain.svg"],
		["Tailwind · woven rule", "tailwind/weave.svg"],
	]],
];
