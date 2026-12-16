---
type: Guide
title: "Rebuilding the Dabaoski drafting desk"
description: "Build the review index for the Dabaoski introduction, articles and artwork, with an optional local campaign shelf."
resource: /drafting/README.md
status: draft
generated:
  by: "model:openai/gpt-6.2-sol#high"
  at: "2026-12-15"
updated:
  by: "model:openai/gpt-6.2-sol#high"
  at: "2026-12-16"
sources:
  - resource: "opencode://ses_d842897e6ffeWI65qNXu4gvfum"
    title: "Built the review index and local campaign shelf, and prepared technical-diagram reviews and handoffs"
  - resource: "opencode://ses_d83a326afffe6tOdHjqy5mQpRj"
    title: "Integrated the introduction, article review paths, local campaign shelf and shared Dabaoski masthead"
  - resource: /design/pinout/README.md
    title: "Pinout editorial brief and local authoring references"
  - resource: /design/afterglow/content0.gpt63a.md
    title: "Capability-first introduction and connected reading routes"
  - resource: /logos/README.md#masthead
    title: "Shared masthead dimensions and light and dark lettering"
---

# Rebuilding the drafting desk

From the checkout root, using Node 26 and Pandoc 3.1.11.1:

```sh
node drafting/build.ts
```

Open [the drafting desk](index.html) directly from disk or serve the **checkout
root** with `python3 -m http.server --bind 127.0.0.1 8000` and open `/drafting/`.
The [Dabaoski introduction](../afterglow/index.html) starts the public reading
sequence. The [site masthead](../logos/README.md#masthead) links back there
from the desk, reading copies and local shelf. The desk links the introduction
sections directly and lets reviewers compare
the four borders and the cutout renderer. It brings the five technical
chapters together for review:
open each finished article, compare the reading copy and Markdown, or try
text edits in the browser. The desk also links the earlier Tailwind editions,
gallery prints, proofs, scenes and working art. **Technical diagrams** puts
the Pinout figures beside the diagram book and the Xous execution diagrams.
Open **Manuscripts and notes** for editorial and production material.

When other work lands, run the build again. Check the count in its output and
open the updated index: the gallery rows come from `gallery.js`, and Pinout
pages and diagram plates appear when their own builds have produced them. The
desk links to those outputs; the native commands are `pandoc lua pinout/render.lua`
and `node diagrams/make.ts`.

`drafting/shelves.ts` holds the reviewed routes, including the
[Xous execution diagrams](../xous-diagrams/index.html). The desk omits
optional links whose files are absent. For an integration handoff, include the
entry page, the anchors worth comparing, any disk/HTTP differences, and the
native build command. The desk build refreshes its index and reading copies.

New `.md`, `.markdown` and `.mdx` files in the checkout appear on the next build.
The desk skips hidden paths, symlinks, agent instructions and common build and
dependency directories. Each reading copy uses the source path with `.html`
appended under `drafting/read/`. For example, the [Pinout brief](../design/pinout/README.md)
renders to `drafting/read/design/pinout/README.md.html`. Rebuild after edits, moves
or deletions. The build removes stale generated copies.

Use ordinary Markdown for prose, diagrams in code fences, and relative links
for figures and other pages. Leading `/` in a document link refers to this
checkout's root. Existing heading IDs and explicit `<a id="…"></a>` anchors
are kept. Other embedded HTML and JSX components are not rendered; link to a
proof page or use a Markdown image when a figure needs to appear in the reader.

The reading copies omit YAML front matter and turn private local links into
citations. The **Original Markdown** links still show the originals, including
any source metadata.

## Local campaign shelf

For private review with the two authoring workspaces on this machine:

```sh
node drafting/build.ts --local-campaigns
```

Open **Local campaign shelf** from the drafting desk, or open
`drafting/local/index.html` directly when JavaScript is disabled. Before the
local copies exist, the desk links to these instructions. The exact paths in
`drafting/campaigns.ts` cover the five Wave 0 articles and their companion
notes, the scene kit and relevant technical docs in `~/src/le-baoski`, plus the
ten older pieces and expert sheet under `~/r/le-baoski/campaign/`. “Firmware
checkout” citations point into `~/src/le-baoski`; older campaign drafts retain
their names and technical identifiers. The local copies preserve prose, code,
captions and text diagrams. The exporter omits front matter and publishing
bindings, replaces personal deployment hosts with an example hostname and
renders the illustration code without running it.

`drafting/local/` is gitignored. Use disk or a loopback HTTP server for those
pages. The plain command does not read the external workspaces, and the
drafting desk still opens a previously generated shelf. Exclude
`drafting/local/` if copying the checkout to a server.
