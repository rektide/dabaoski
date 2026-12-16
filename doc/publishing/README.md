---
type: Guide
title: Publish Dabaoski on Wisp
description: Package the public edition, check it on its Wisp URL, and attach the verified launch domain.
resource: /doc/publishing/README.md
status: draft
generated: { by: "model:openai/gpt-6.2-sol#high", at: "2026-12-16" }
sources:
  - resource: "opencode://ses_d83891a8dffe37qR7y9uWA79bK"
    title: "Confirmed domain ownership, packaged and released the first edition, and verified both public URLs"
  - resource: "file:///home/rektide/r/wisp.md"
    title: "Operator’s Wisp account, domain inventory, and versioned deployment notes"
  - resource: "https://docs.wisp.place/cli/"
    title: "Wisp CLI, site addresses, and upload limits"
  - resource: /scripts/package-site.ts
    title: "Public file list and isolated build"
---

# Publish Dabaoski on Wisp

The public edition opens with **Afterglow** at `/` and `/afterglow/`, the
five **Pinout** articles under `/pinout/`, and **Switchyard** (One assertion
on Xous) at `/xous-diagrams/`. Linked plates and the board turntable ship
with it. The drafting desk, art gallery, Key change player, and source
manuscripts stay in the checkout.

The primary domain is [dabaoski.superbfowle.at](https://dabaoski.superbfowle.at/),
on the `jauntywunderkind.bsky.social` Wisp account. Its first release,
[`dabaoski-20261216-01`](https://dabaoski-20261216-01--jaunty.sites.wisp.place/),
contains 105 files. The homepage, all five articles, Switchyard, and the
Afterglow models were verified on the live site. The `baoski.superbfowle.at`,
`lebaoski.superbfowle.at`, `baoski.wisp.place`, and `lebaoski.wisp.place` aliases
are verified and remain unmapped.

## 1. Build and preview locally

From the `lebaosite` root, with Node 26:

```sh
bundle=$(node scripts/package-site.ts)
python3 -m http.server 8000 --bind 127.0.0.1 --directory "$bundle"
```

The packager takes the rendered HTML and assets from the checkout. When
manuscripts or diagram sources change, regenerate and review the affected
pages before packaging. See the build commands for
[Afterglow](/afterglow/README.md), [Pinout](/pinout/README.md), and
[Switchyard](/xous-diagrams/README.md#regenerate-and-check).

The script checks that local resource paths are present and the folder fits
Wisp's published limits. Each run prints a fresh
`.test-agent/wisp/release-…/site` path. Upload that `site` folder. For a
reproducible release, package from the reviewed revision.

At <http://127.0.0.1:8000/> check that Afterglow opens at `/`, all five
articles open from its reading list, and Switchyard opens at
[`#race`](http://127.0.0.1:8000/xous-diagrams/#race) and can change schedules.
Try the board viewer and the Afterglow stills
([`?renderer=stills`](http://127.0.0.1:8000/?renderer=stills)) as well.

## 2. Deploy a candidate and check its Wisp URL

The installed `wispctl` 2.1.2 is already authenticated for the owning
account. Use a fresh release name for each upload you intend to retain.

```sh
handle=jauntywunderkind.bsky.social
release=dabaoski-20261216-01  # example; choose an unused name
wispctl deploy "$handle" --path "$bundle" --site "$release"
```

The returned `URL:` is public even before a custom domain is attached. Open
it and repeat the local checks there, including a direct Pinout article URL
and a Switchyard fragment. Check that the live Afterglow renderer loads both
models and that a nonexistent path returns a 404. Wisp also accepts the
packaged folder through its [web editor](https://wisp.place/editor).

## 3. Attach the launch domain

After approving the candidate and choosing the primary domain:

```sh
domain=dabaoski.superbfowle.at
wispctl domain status "$handle" --domain "$domain"
wispctl domain add-site "$handle" --domain "$domain" --site "$release"
wispctl list domains "$handle"
```

Open `https://$domain/` and check the homepage and a deep link again. The
same release can be attached to another verified domain if it should serve
the same site. For later releases, retain the old release name: if needed,
map the domain back to that name using `domain add-site` without re-uploading
its files. The first deploy has no previous site to roll back to.
