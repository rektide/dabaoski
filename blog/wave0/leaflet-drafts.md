---
type: Guide
title: Save and revise a standalone Leaflet draft
description: A verified Leafbud workflow for drafting from repository MDX while keeping the editable binding private.
resource: /blog/wave0/leaflet-drafts.md
status: active
generated:
  at: 2026-12-13
  by: model:openai/gpt-6.2-sol
sources:
  - resource: "opencode://ses_d92b46f9fffeTWx3gbCYQAl2yK"
    title: Verified the standalone Xous draft save, owner-home visibility, and editor read-back with Leafbud 0.42.0.
  - resource: https://github.com/rektide/leafbud/blob/main/doc/cli/README.md
    title: Leafbud CLI command and recovery contract
  - resource: https://github.com/rektide/leafbud/blob/main/doc/mdx/README.md
    title: Leafbud MDX and native blocks
---

# Save and revise a standalone Leaflet draft

Leafbud `push` saves Leaflet’s native editor. That produces an editable draft, without releasing a public ATProto document. Use the account owner’s existing Leaflet login for this workflow. The CLI takes the cookie from `LEAFLET_AUTH_TOKEN` or the XDG `leafbud/auth-token` file; keep it out of arguments and shell tracing. `--handle` sets an authoring default and does not authenticate. The draft’s editor URL is itself a permission token: someone who gets it may be able to edit without logging into the owner’s account. Keep the URL, bound MDX, and command receipts out of the repository, chat, and shared logs. The owner can open the draft by title from [Leaflet Home](https://leaflet.pub/home).

## First save: create one new draft

From the repository, choose the exact revision and source file. Use a new, user-only workspace for each draft. Copy the source without changing the repository. For managed, unbound MDX, check that top-level `publication: null` is explicit (omitting it can select the globally configured publication), that `@leafbud.state` is `draft`, and that there is no `@leaflet.binding` or pending save. For plain MDX, create a private unbound template with `leafbud --root "$root" create "$file" --standalone --title "Title"` instead of the `git show` step, then put the authored body into it. This example starts from the original, already-unbound Xous source:

```sh
umask 077
root="$HOME/.local/share/leafbud/le-baoski-wave0" # choose a fresh name for a new draft
source="blog/wave0/xous0.gpt63a.mdx"
revision="a2a015b5463510eda72462f73d1c960cd14e7871"
file="$root/${source##*/}"
mkdir -p "$HOME/.local/share/leafbud"
mkdir -m 700 "$root" && mkdir -m 700 "$root/receipts" &&
  git show "$revision:$source" > "$file"
```

If the directory already exists, stop. To revise Xous, use the existing bound copy and the update procedure below. Before a first save, check media: local images can go into public asset storage even for a draft. Keep any material that must stay private out of those uploads.

```sh
# Set root and file as above. Substitute the intended account's handle and DID.
lb() { leafbud --root "$root" --base-url https://leaflet.pub "$@"; }
set -o pipefail
lb remote list --state draft --json 2>"$root/receipts/auth.stderr" |
  jq -e --arg handle "$expected_handle" --arg did "$expected_did" \
    '.identity | select(.handle == $handle and .did == $did) | true'
lb check "$file" >"$root/receipts/check.txt" 2>&1
lb push "$file" --create --json \
  >"$root/receipts/create-preview.json" 2>"$root/receipts/create-preview.stderr"
```

Proceed only if the identity check returns `true`, validation succeeds, and the preview selects exactly one `would-bind-and-save` item with no unintended effects. Then run once:

```sh
lb push "$file" --create --yes --json \
  >"$root/receipts/create-result.json" 2>"$root/receipts/create-result.stderr"
```

The verified first save reported `saved` and `mint-draft: 1`. Leafbud now owns the binding, receipts, and block keys in the private copy. Keep that copy for later edits.

## Revise the same draft

For Xous, reopen `~/.local/share/leafbud/le-baoski-wave0/xous0.gpt63a.mdx`. Start with `status` and `diff` as below to confirm the current draft is clean. Apply the new author revision **to the bound file** rather than replacing it with an unbound repository copy. Preserve `@leaflet`, `@leafbud`, and existing `<Block>` keys; insert new blocks without inventing keys. Leafbud prepares them on save. A small standalone app can be a literal HTML block:

```mdx
<Html html={"<style>output{font-weight:bold}</style><button>Reply</button><output></output><script>document.querySelector('button').onclick=()=>document.querySelector('output').textContent='Received'</script>"} height={320} />
```

Use a single literal string with inlined HTML, CSS, and JS. Leaflet runs it in a sandboxed iframe without same-origin access. Keep it independent of the parent page, external resources, and persistent storage. `leafbud check` validates the MDX shape; it does not run the app. A hosted `<Embed url="https://…" />` instead requires a host that permits framing and contacts that host when viewed.

```sh
lb check "$file" >"$root/receipts/update-check.txt" 2>&1
lb push "$file" --no-create --state draft --json \
  >"$root/receipts/update-preview.json" 2>"$root/receipts/update-preview.stderr"
# Only after reviewing one would-save item for the same draft:
lb push "$file" --no-create --state draft --yes --json \
  >"$root/receipts/update-result.json" 2>"$root/receipts/update-result.stderr"
```

## Read back after either save

```sh
lb status "$file" --json >"$root/receipts/status.json" 2>"$root/receipts/status.stderr"
TMPDIR="$root/receipts" lb diff "$file" --tool diff --tool-arg=-u --tool-exit diff \
  >"$root/receipts/editor-diff.txt" 2>"$root/receipts/editor-diff.stderr"
```

Require a single `clean` item, `endpoints_equal: true`, remote freshness `current`, release state `not-published`, and an empty readable diff. Check the draft appears under the intended account on Leaflet Home. For Xous we also matched the bound identity privately to its owner-home entry, which reported draft, read/write rights, and no publication or published-document linkage.

If the CLI reports drift, a changed binding, a skipped item, or a pending or uncertain save, stop. Compare `status` and `diff` privately; `lb recover "$file" --json` previews the retained attempt. Don’t force a direction, strip state to retry, guess the target by title, or run another create. Reconcile with the author or account owner before saving again.

**Update handoff:** Give the draft operator the committed unbound revision (path and commit), the exact insertion points, each self-contained HTML bundle and desired height, and the expected interactions and fallback prose. Keep those inputs in the repository; use the private bound copy for the actual save.
