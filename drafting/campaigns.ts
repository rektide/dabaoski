import { readFile, realpath } from "node:fs/promises";
import { homedir } from "node:os";
import { join, relative } from "node:path";

const wave = "le-baoski/blog/wave0";
const kit = "le-baoski/blog/kit";
const earlier = "campaign";

// Exact paths only. The two original indexes include authoring or delivery
// records; the desk uses its own reading order instead.
const opening = [
	"lead0.gpt63a",
	"using-a-key0.gpt63a",
	"xous0.gpt63a",
	"ctap0.gpt63a",
	"system0.gpt63a",
];
export const campaignShelves = [
	{
		title: "Wave 0 · five opening essays",
		paths: opening.map((name) => `${wave}/${name}.mdx`),
	},
	{
		title: "Wave 0 · evidence, reader key and illustration kit",
		paths: [
			...opening.map((name) => `${wave}/${name}.md`),
			`${wave}/reader-key.md`,
			`${kit}/README.md`,
			`${kit}/design0.gpt63a.md`,
			`${kit}/xous/feedback0.gpt63a.md`,
			`${kit}/xous/slips.ts`,
			`${kit}/xous/lamps.ts`,
			`${kit}/xous/post.json`,
		],
	},
	{
		title: "Earlier campaign · ten essays and the expert drill sheet",
		paths: [
			"zero-crypto-in-the-usb-parser.mdx",
			"presence-without-async.mdx",
			"zkn-aes.mdx",
			"combohash-sha2.mdx",
			"ctap22-and-sk-keys.mdx",
			"rram-encrypted-kv-store.mdx",
			"upstream-signed-recipes-and-hil.mdx",
			"attestation-and-vendor-commands.mdx",
			"experimental-ml-dsa-stack.mdx",
			"sovereign-silicon-tranquil-pds.mdx",
			"expert-drill-sheet.md",
		].map((name) => `${earlier}/${name}`),
	},
	{
		title: "Firmware checkout · technical references",
		paths: [
			"BUILD_AND_FLASH.md",
			"DEVELOPMENT.md",
			"FEATURES.md",
			"UPSTREAM_ISSUES.md",
			"XOUS_ARCHITECTURE.md",
			"XOUS_PACKAGING_ANALYSIS.md",
		].map((name) => `le-baoski/docs/${name}`),
	},
];

const standaloneTitles: Record<string, string> = {
	"slips.ts": "Two slips · illustration source",
	"lamps.ts": "Two lamps · illustration source",
	"post.json": "Two slips and Two lamps · placement plan",
};

export async function readCampaign(source: string): Promise<string> {
	const old = source.startsWith(`${earlier}/`);
	const base = await realpath(join(homedir(), old ? "r/le-baoski/campaign" : "src/le-baoski"));
	const target = join(base, source.slice(source.indexOf("/") + 1));
	if (relative(base, await realpath(target)) !== relative(base, target)) {
		throw new Error(`Unexpected symlink in campaign source: ${source}`);
	}
	const input = await readFile(target, "utf8");
	const filename = source.split("/").at(-1)!;
	if (standaloneTitles[filename]) {
		const language = filename.endsWith(".ts") ? "typescript" : "json";
		return `# ${standaloneTitles[filename]}\n\n~~~~${language}\n${input}\n~~~~\n`;
	}
	const clean = input
		.replaceAll(/^\s*<Block entity="[^"]+" create=\{true\}\s*\/>\s*$/gm, "\n")
		.replaceAll(/^\s*\{\/\*[^]*?\*\/\}\s*$/gm, "\n")
		.replaceAll(/^\s*<PageLink page="draft:extensions"\s*\/>\s*$/gm, "\n[Read the nine-extension field guide](#extension-field-guide).\n")
		.replace(/^\s*<Page draft="extensions" kind="linear">\s*\n+# /m, "\n## ")
		.replace("## The nine extensions in CTAP 2.2\n", "## The nine extensions in CTAP 2.2 {#extension-field-guide}\n")
		.replace(/^[ \t]*<PageLink page="draft:diagram-notes"[ \t]*\/>[ \t]*$/m, "[Open the diagram notes](#who-waits-for-the-tap)")
		.replace(/^[ \t]*<Page draft="diagram-notes" kind="linear">[ \t]*\n+/m, "")
		.replaceAll(/^\s*<\/Page>\s*$/gm, "\n")
		.replaceAll(/\b[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}\b/gi, "[local ID omitted]")
		.replaceAll(/(?:[a-z0-9-]+\.)*superbfowle\.at\b/gi, "pds.example");
	if (filename === "feedback0.gpt63a.md") return clean.replace(/^Ignored directory `\.test-agent\/kit\/xous\/`:.*$/m, "");
	return clean;
}

export function publicCampaignUrl(target: string): boolean {
	// Only upstream source, specification and documentation links present in the
	// reviewed inputs. Unrecognized domains (including draft services) stay inert.
	const url = new URL(target);
	if (url.username || url.password || url.search) return false;
	if (url.hostname === "github.com" || url.hostname === "api.github.com") {
		return /^\/(?:repos\/)?(?:betrusted-io|djmdjm|google|orgs\/community)\//i.test(url.pathname);
	}
	return ["fidoalliance.org", "www.w3.org", "datatracker.ietf.org", "manpages.debian.org"].includes(url.hostname);
}

export function checkCampaignHtml(html: string, source: string): void {
	const privateValue = /\b(?:file|opencode|agy|vscode|obsidian|at):\/\/[^\s`<>]+|https?:\/\/(?:[^/"\s]+\.)?leaflet\.pub\b|\bsuperbfowle\.at\b|(?:did:plc:[a-z0-9]{24})|\b[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}\b|(?:\/home\/|~\/)(?:[^/\s]+\/)?(?:Downloads|\.cache|l\/d)\b|@leafbud|@delivery|\b(?:PageLink page|Page draft|Block entity)=/i;
	if (privateValue.test(html)) throw new Error(`Private material in campaign reading copy: ${source}`);
}
