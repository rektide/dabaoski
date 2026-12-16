---
type: guide
title: "OpenSSH ES384 (`ecdsa384-sk`) Hardware Security Keys with `Dabaoski` on Dabao"
description: "Authoritative guide to OpenSSH's December 2026 ES384 (NIST P-384, COSE -35) FIDO2 security-key support (`ecdsa384-sk` / `sk-ecdsa-sha2-nistp384@openssh.com`), version and libfido2 requirements, building openssh-portable side-by-side on hosts running <= 10.6p2, and end-to-end daily use with Baochip Dabao running `Dabaoski`."
resource: "/docs/OPENSSH_ES384_SK.md"
status: active
date: 2026-12-15
sources:
  - resource: "opencode://ses_d82e1c7bcffeKrGhIMlV8BmaGg"
    title: "Dabaoski naming migration and local link updates"
  - resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9"
    title: "Parent session commissioning the OpenSSH ES384 (`ecdsa384-sk`) guide and accuracy reconciliation for le-baoski"
  - resource: "agy://5b898006-1225-4b81-b534-f6610cd33f50"
    title: "Research and authoring session verifying December 2026 OpenSSH `ecdsa384-sk` upstream support, local OpenSSH 10.6p2 / libfido2 1.17.0 baseline, and le-baoski ES384 vault architecture"
  - resource: "agy://dbe6d3d7-37dd-4d40-a89f-0bd4e228f857"
    title: "OpenSK upgrade session migrating Cargo.toml from djmdjm/OpenSK@46a7593d to upstream google/OpenSK@7d889497 (merged PR #850 ES384 and PR #854 credential ID v2) and refreshing references"
  - resource: "/Cargo.toml"
    title: "Workspace dependency pinning upstream `google/OpenSK` (rev `7d889497`, including merged PR #850 ES384) with `es384` enabled by default"
  - resource: "/docs/DAILY_DRIVER_FIDO2.md"
    title: "Daily-driver Linux FIDO2 guide for Dabaoski on Dabao (OpenSSH, pam-u2f, systemd-cryptenroll)"
  - resource: "/docs/FEATURES.md"
    title: "Dabaoski mix-and-match Cargo feature catalog, HW ComboHash SHA-2, and RRAM build recipes"
  - resource: "/crates/dabaoski-crypto/README.md"
    title: "dabaoski-crypto ES384 (P-384 + SHA-384), hardware accelerators, and RV32IMAC footprint measurements"
  - resource: "/crates/dabaoski-crypto/src/vault.rs"
    title: "Isolated CryptoVault ChaCha20-Poly1305 opaque handle wrapping (`KeyAlgTag::EcdsaP384 = 2`, 76 B handle)"
  - resource: "/crates/dabaoski-crypto/src/api.rs"
    title: "Single-page Xous IPC wire constants for ES384 (`P384_FIELD_LEN = 48`, `WRAPPED_ES384_HANDLE_LEN = 76`)"
  - resource: "/crates/dabaoski-env/README.md"
    title: "44 KiB RRAM capacity measurements (up to 215 encrypted ES384 resident keys)"
  - resource: "/services/dabaoski-ctap-svc/Cargo.toml"
    title: "dabaoski-ctap-svc Cargo features confirming ES384 requires zero extra feature flags"
  - resource: "/services/dabaoski-crypto-svc/Cargo.toml"
    title: "dabaoski-crypto-svc Cargo features confirming default HW Zkn AES-256 and HW SCE ComboHash SHA-2"
  - resource: "https://github.com/openssh/openssh-portable"
    title: "Upstream OpenSSH Portable source tree (December 2026 `ecdsa384-sk` / `sk-ecdsa-sha2-nistp384@openssh.com` commits)"
  - resource: "https://man.openbsd.org/ssh-keygen.1"
    title: "OpenBSD `-current` ssh-keygen(1) manual documenting `-t ecdsa384-sk`, `-O resident`, `-O verify-required`, and `-K`"
  - resource: "https://man.openbsd.org/sshd_config.5"
    title: "OpenBSD `-current` sshd_config(5) manual documenting `sk-ecdsa-sha2-nistp384@openssh.com` and `CASignatureAlgorithms`"
  - resource: "https://man.openbsd.org/ssh_config.5"
    title: "OpenBSD `-current` ssh_config(5) manual documenting default `~/.ssh/id_ecdsa384_sk` identity path"
  - resource: "https://github.com/google/OpenSK/pull/850"
    title: "google/OpenSK PR #850 by djmdjm & ia0 adding ES384 support for OpenSK credentials"
  - resource: "https://github.com/Yubico/libfido2"
    title: "Yubico libfido2 (`COSE_ES384` / `<fido/es384.h>` introduced in release 1.12.0, September 2022)"
---

# OpenSSH ES384 (`ecdsa384-sk`) Hardware Security Keys with `Dabaoski` on Dabao

Hardware-backed **NIST P-384 / SHA-384 (COSE `-35`, ES384)** FIDO2 keys are the exact cryptographic reason `Dabaoski` builds on upstream **`google/OpenSK`** (with merged [`#850`](https://github.com/google/OpenSK/pull/850) ES384 support) and Baochip-1x's hardware **SCE ComboHash SHA-384** engine.

In **December 2026**, OpenSSH upstream (`djm@cvs.openbsd.org` / GitHub `djmdjm`) added native support for **ES384 FIDO security keys** (`ecdsa384-sk` / `sk-ecdsa-sha2-nistp384@openssh.com`), explicitly tested against YubiKey (firmware 5.6+) and Damien Miller's `djmdjm/OpenSK@es384` branch — which has since merged upstream into **`google/OpenSK`** (PR `#850`, pinned at `rev = "7d889497"` in `Dabaoski`'s [`Cargo.toml`](../Cargo.toml))!

This guide documents:
1. The exact upstream OpenSSH & `libfido2` status as of December 2026 (including what changed compared to OpenSSH 8.2–10.6p2).
2. Why `Dabaoski` on Baochip Dabao supports `ecdsa384-sk` out of the box with **zero extra Cargo features**.
3. Step-by-step setup: host verification (and side-by-side `openssh-portable` build for distros still on <= 10.6p2), key generation, server configuration, resident-key roaming, live `ssh -vvv` debugging, and a fallback matrix for mixed SSH fleets.

---

## 1. Exact OpenSSH ES384 Status & Version Requirements

### Historical Reality vs. December 2026 Upstream Support

| Era / OpenSSH Version | Supported `-sk` Key Types | ES384 (`-35`) Support? | Notes |
| --- | --- | :---: | --- |
| **OpenSSH 8.2 – 10.6p2** *(10.6 released 2026-10-06; 10.6p2 released 2026-11-05)* | `ecdsa-sk` (NIST P-256 only), `ed25519-sk` | **No** | `PROTOCOL.u2f` stopped at P-256 (`-7`) and Ed25519 (`-8`). `-t ecdsa-sk -b 384` was never accepted; older docs correctly noted no P-384 `-sk` existed yet. |
| **OpenBSD `-current` & `openssh-portable` `master`** *(landed early December 2026; targeting **OpenSSH 10.7+**)* | `ecdsa-sk` (P-256), **`ecdsa384-sk` (P-384)**, `ed25519-sk` | **Yes (native)** | Added by Damien Miller (`djm@`) alongside OpenSSH's shift to NIST P-384 defaults and hybrid post-quantum preparation. Explicitly *"Tested against Yubikey and (modified) OpenSK"*. |

### Exact Protocol Identifiers (Verified Against OpenBSD `-current` Manuals)

Notice the exact CLI name: it is **`ecdsa384-sk`** — **not** `es384-sk`, and **not** `ecdsa-sk -b 384` (`-b` is not used to switch curves on `-sk` keys):

| Layer | Exact Identifier |
| --- | --- |
| `ssh-keygen -t` / `ssh-keyscan -t` argument | **`ecdsa384-sk`** |
| Default private / public identity files (`ssh_config(5)`) | **`~/.ssh/id_ecdsa384_sk`** and **`~/.ssh/id_ecdsa384_sk.pub`** |
| Public key & signature wire type (`authorized_keys`, `PubkeyAcceptedAlgorithms`) | **`sk-ecdsa-sha2-nistp384@openssh.com`** |
| OpenSSH certificate type (`CASignatureAlgorithms`, host/user certs) | **`sk-ecdsa-sha2-nistp384-cert-v01@openssh.com`** |
| WebAuthn signature algorithm (`sshd_config(5)`) | **`webauthn-sk-ecdsa-sha2-nistp384@openssh.com`** |
| FIDO2 / CTAP2 COSE algorithm (`libfido2` `COSE_ES384`) | **`-35`** (`EC2`, curve `2` = NIST P-384 / `secp384r1`, SHA-384) |

### Local Host Check (Verified 2026-12-15 After Local OpenSSH Upgrade)

Distro packages of `OpenSSH 10.6p2` predate the early-December 2026 ES384 commit, whereas a build from `openssh-portable` `master` (which still reports `OpenSSH_10.6p2` until `10.7` is tagged) advertises full ES384 `-sk` support alongside `libfido2 1.17.0`:

```text
$ ssh -V
OpenSSH_10.6p2, OpenSSL 3.6.3 9 Jun 2026

$ ssh -Q key | grep -i sk
sk-ssh-ed25519@openssh.com
sk-ssh-ed25519-cert-v01@openssh.com
sk-ecdsa-sha2-nistp256@openssh.com
sk-ecdsa-sha2-nistp256-cert-v01@openssh.com
sk-ecdsa-sha2-nistp384@openssh.com
sk-ecdsa-sha2-nistp384-cert-v01@openssh.com

$ ssh -Q sig | grep -i sk
sk-ssh-ed25519@openssh.com
sk-ecdsa-sha2-nistp256@openssh.com
webauthn-sk-ecdsa-sha2-nistp256@openssh.com
sk-ecdsa-sha2-nistp384@openssh.com
webauthn-sk-ecdsa-sha2-nistp384@openssh.com

$ pkg-config --modversion libfido2
1.17.0
```

> **Quick rule:** Don't rely on `ssh -V` alone — always verify `ssh -Q key | grep -i nistp384` to confirm whether your installed `ssh` binary includes the December 2026 ES384 `-sk` support.

### Component Requirements Summary

1. **Client `libfido2` >= `1.12.0`** *(released September 22, 2022)*: introduced `COSE_ES384` (`-35`) and `<fido/es384.h>` (`es384_pk_new`, `es384_pk_to_EVP_PKEY`, etc.). Virtually every modern Linux distribution (`libfido2 1.14`–`1.17+`) already meets this requirement.
2. **Client OpenSSH >= `10.7`** *(or a build from `openssh/openssh-portable` `master` / OpenBSD `-current` after early December 2026, compiled with `--with-security-key-builtin`)*: needed for `ssh-keygen -t ecdsa384-sk`, `ssh`, `ssh-agent`, and `ssh-add -K` / `ssh-keygen -K`.
3. **Server `sshd` >= `10.7`** *(or `openssh-portable` `master`)*: required on the target host so `sshd` recognizes `sk-ecdsa-sha2-nistp384@openssh.com` in `authorized_keys` and verifies the P-384/SHA-384 hardware signature. **The server does NOT need `libfido2` or USB hardware** — only OpenSSL P-384 verification inside `sshd`.
4. **FIDO2 Authenticator advertising `es384` (COSE `-35`)**: **`Dabaoski` on Dabao** (enabled by default in **every** firmware recipe) or commercial authenticators such as YubiKey firmware 5.6+.

---

## 2. Why `Dabaoski` Is Purpose-Built for OpenSSH ES384

```mermaid
flowchart LR
  subgraph Host["Linux Host (OpenSSH 10.7+ / master)"]
    ssh_cli["ssh / ssh-keygen -t ecdsa384-sk"]
    sk_usbhid["OpenSSH sk-usbhid (internal)"]
    libfido2["libfido2 >= 1.12.0 (COSE_ES384 = -35)"]
  end

  subgraph Dabao["Baochip Dabao (Dabaoski, USB 1d50:6197)"]
    usb_hid["USB FIDO HID 0xF1D0"]
    ctap_svc["dabaoski-ctap-svc (google/OpenSK + ES384)"]
    pres_svc["dabaoski-presence-svc (PB12 captouch / GPIO)"]
    crypto_svc["dabaoski-crypto-svc (Isolated MMU Vault)"]
    hw_sha["Baochip-1x SCE ComboHash SHA-384"]
    store_svc["dabaoski-store-svc (44 KiB Encrypted RRAM)"]
  end

  ssh_cli --> sk_usbhid --> libfido2 --> usb_hid
  usb_hid <--> ctap_svc
  ctap_svc <--> pres_svc
  ctap_svc -- "76 B opaque handle + msg (1 IPC page)" --> crypto_svc
  crypto_svc <--> hw_sha
  ctap_svc <--> store_svc
```

1. **Direct upstream lineage (`google/OpenSK` + merged PR #850):** [`Cargo.toml`](../Cargo.toml) pins `opensk` directly to upstream `google/OpenSK` (`develop`, `rev = "7d889497"`, containing Damien Miller's merged [`google/OpenSK#850`](https://github.com/google/OpenSK/pull/850) ES384 implementation and `#854` unbounded CBOR credential ID v2) with `features = ["es384", "config_command"]`. That is the exact upstreamed OpenSK ES384 codebase Damien Miller developed and tested OpenSSH `ecdsa384-sk` against.
2. **Zero extra Cargo features (enabled in every recipe):** Unlike `ed25519` (which is opt-in and costs `+58.6 KiB` RRAM across `dabaoski-crypto-svc` + `dabaoski-ctap-svc`), **`es384` is ON by default** in minimal [Recipe A](FEATURES.md#recipe-a--default-minimal-passkey-key-es256--es384-bare-dabao-pb12-captouch-hw-combohash--zkn-aes) as well as Recipes B, B+, C, and D. A lean ES256 + ES384 Dabao image (`panic = "abort"`) leaves **`+180.2 KiB`** free in stock `872.75 KiB` RRAM (or `+152.2 KiB` with full BIO captouch/WS2812) without needing `ed25519` at all!
3. **Hardware SCE ComboHash SHA-384 acceleration (`dabaoski-xous-sha2`):** On `board-dabao`, `HwSha384` accelerates both CTAP2 message hashing (`authData || clientDataHash`) and RFC 6979 deterministic ECDSA nonce derivation for P-384, removing software `sha2::` symbols entirely (`−41.6 KiB` MiniELF) and running a NIST KAT self-test on boot.
4. **MMU-isolated P-384 key vault (`dabaoski-crypto-svc`):** Raw 48-byte NIST P-384 private scalars never enter `dabaoski-ctap-svc`. [`CryptoVault`](../crates/dabaoski-crypto/src/vault.rs) wraps each P-384 scalar inside a **76-byte ChaCha20-Poly1305 opaque handle** (`12 B nonce || 48 B ciphertext || 16 B Poly1305 tag`) bound to domain-separated AAD `b"baosk-crypto-key-v1\x02"` (`KeyAlgTag::EcdsaP384 = 2`). Cross-algorithm handle confusion with 60-byte ES256 (`tag = 1`), ECDH (`tag = 3`), or Ed25519 (`tag = 6`) handles fails Poly1305 verification immediately, and IPC pages are scrubbed with `volatile_clear()` after every call.
5. **Generous 44 KiB RRAM capacity for ES384 resident keys:** Per [`crates/dabaoski-env/README.md`](../crates/dabaoski-env/README.md), Dabao's 44 KiB encrypted `wasefire-store` partition (`10,411` usable words = `41,644 B`) physically holds up to **215 encrypted ES384 resident keys** (158 B each) with `largeBlobs` disabled (**204** with `large-blobs-2k`, **194** with `large-blobs-4k`). Non-resident `ecdsa384-sk` keys store **0 bytes** in RRAM because Dabao wraps the credential into the host-held key handle.

---

## 3. Step-by-Step Usage Guide with Dabao

Assumes your Dabao is flashed with any production `Dabaoski` recipe (Recipe A, B, B+, or C — see [`docs/DAILY_DRIVER_FIDO2.md`](DAILY_DRIVER_FIDO2.md#0-recommended-dabaoski-daily-driver-build--flash-profile-recipe-b)), udev rules (`70-baochip-dabao.rules`) are installed, and a FIDO2 ClientPIN is set (`fido2-token -S "$DEV"`).

### Step 1 — Verify Host OpenSSH, `libfido2`, and Dabao ES384 Support

```bash
# 1. Check host OpenSSH version and whether sk-ecdsa-sha2-nistp384@openssh.com is compiled in
ssh -V
ssh -Q key | grep -i '^sk-'
ssh -Q sig | grep -i 'sk-'

# Expected when your OpenSSH supports ES384 (10.7+ or openssh-portable master):
#   sk-ecdsa-sha2-nistp384@openssh.com
#   sk-ecdsa-sha2-nistp384-cert-v01@openssh.com
#   webauthn-sk-ecdsa-sha2-nistp384@openssh.com

# 2. Check libfido2 version (must be >= 1.12.0 for COSE_ES384)
pkg-config --modversion libfido2

# 3. Verify Dabao advertises es384 (COSE -35) in authenticatorGetInfo
DEV="$(fido2-token -L | awk -F: '/vendor=0x1d50, product=0x6197/{print $1; exit}')"
fido2-token -I "$DEV" | grep -E 'version strings|algorithms|aaguid|options'
# Expected algorithms line includes: es256 (public-key), es384 (public-key)
```

#### If Your Host Still Ships OpenSSH <= 10.6p2: Build `openssh-portable` Side-by-Side

Until your Linux distribution packages OpenSSH 10.7+, you can compile `openssh/openssh-portable` `master` into an isolated prefix (`/opt/openssh-es384`) without touching system `/usr/bin/ssh` or `/usr/sbin/sshd`:

```bash
# Debian / Ubuntu build prerequisites (libfido2-dev must be >= 1.12.0)
sudo apt install -y autoconf automake build-essential libssl-dev zlib1g-dev libfido2-dev libcbor-dev

git clone https://github.com/openssh/openssh-portable.git ~/src/openssh-portable
cd ~/src/openssh-portable
autoreconf -fi
./configure --prefix=/opt/openssh-es384 --with-security-key-builtin
make -j"$(nproc)"
sudo make install

# Verify the side-by-side build advertises ES384 -sk support
/opt/openssh-es384/bin/ssh -V
/opt/openssh-es384/bin/ssh -Q key | grep nistp384
# Expected:
#   ecdsa-sha2-nistp384
#   ecdsa-sha2-nistp384-cert-v01@openssh.com
#   sk-ecdsa-sha2-nistp384@openssh.com
#   sk-ecdsa-sha2-nistp384-cert-v01@openssh.com
```

> **Tip:** To use the side-by-side binaries conveniently in your shell, prepend `/opt/openssh-es384/bin` to `PATH` (or invoke `/opt/openssh-es384/bin/ssh-keygen`, `/opt/openssh-es384/bin/ssh`, and `/opt/openssh-es384/bin/ssh-agent` explicitly). Remember to restart `ssh-agent` from the **same** prefix — an older 10.6p2 `ssh-agent` cannot hold `sk-ecdsa-sha2-nistp384@openssh.com` keys!

---

### Step 2 — Generate ES384 (`ecdsa384-sk`) SSH Keys on Dabao

Optional but helpful on bare Dabao (no onboard LED): run `dabaoski-monitor watch` in a side terminal so `[UP PROMPT]` flashes the moment Dabao expects a `PB12`+`GND` fingertip touch:

```bash
./target/release/dabaoski-monitor watch
```

#### Option A — Resident + PIN-Verified ES384 Key (Recommended for Primary Roaming Identity)

Consumes 1 of Dabao's advertised RK slots (`32` default, `64` with `rk-budget-64`, `128` with `rk-budget-128`; up to 215 physically fit in 44 KiB RRAM):

```bash
ssh-keygen -t ecdsa384-sk \
  -O resident \
  -O verify-required \
  -O application=ssh:personal-p384 \
  -O user="$USER-dabao-p384" \
  -C "$USER@dabao-es384" \
  -f ~/.ssh/id_ecdsa384_sk_dabao
```

#### Option B — Non-Resident ES384 Key (0 Bytes in Dabao RRAM)

Wraps the 76-byte vault handle inside the host key-handle file (`~/.ssh/id_ecdsa384_sk` — useless without your physical Dabao):

```bash
ssh-keygen -t ecdsa384-sk \
  -O application=ssh:workstation-p384 \
  -C "$USER@dabao-es384-nonrk" \
  -f ~/.ssh/id_ecdsa384_sk
```

When prompted:
1. Enter your Dabao FIDO2 PIN (mandatory for `-O resident` and `-O verify-required`).
2. Touch the **SE-corner `PB12` + `GND` pads** on bare Dabao for **>= 60 ms** (or press your external `PB1` GPIO button) when OpenSSH prints `Confirm user presence for key ECDSA384-SK` (and `dabaoski-monitor` flashes `[UP PROMPT]`).

Inspect the generated public key and fingerprint:

```bash
cat ~/.ssh/id_ecdsa384_sk_dabao.pub
# sk-ecdsa-sha2-nistp384@openssh.com AAAAInNrLWVjZHNhLXNoYTItbmlzdHAzODRAb3BlbnNzaC5jb20AAAAI... user@dabao-es384

ssh-keygen -l -f ~/.ssh/id_ecdsa384_sk_dabao.pub
# 384 SHA256:... user@dabao-es384 (ECDSA-SK)
```

> **Multiple resident keys:** Always pass a distinct `-O user=<label>` (or distinct `-O application=ssh:<role>`) when creating multiple resident keys on the same Dabao, otherwise CTAP2 overwrites the existing resident credential with the same `(rpId, user.id)` pair.

---

### Step 2b — Local End-to-End Sign & Verify Validation (`ssh-keygen -Y`, No Remote `sshd` Required!)

To validate Dabao's hardware P-384 + SCE ComboHash SHA-384 signature end-to-end on localhost before touching any remote server:

```bash
mkdir -p .test-agent/hil/ssh-es384
printf 'Dabaoski ES384 validation\n' > .test-agent/hil/ssh-es384/msg.txt
printf 'dabao@local %s\n' "$(cat ~/.ssh/id_ecdsa384_sk.pub)" \
  > .test-agent/hil/ssh-es384/allowed_signers

# Sign on Dabao (touch PB12 when prompted!)
ssh-keygen -Y sign -f ~/.ssh/id_ecdsa384_sk -n file .test-agent/hil/ssh-es384/msg.txt

# Verify the hardware P-384 / SHA-384 signature locally
ssh-keygen -Y verify -f .test-agent/hil/ssh-es384/allowed_signers \
  -I dabao@local -n file -s .test-agent/hil/ssh-es384/msg.txt.sig \
  < .test-agent/hil/ssh-es384/msg.txt
# Expected: Good "file" signature for dabao@local with SK-ECDSA-SHA2-NISTP384 key SHA256:...
```

For the full flashing → `PB12` tuning → `ecdsa384-sk` → reboot-persistence walkthrough, see [`docs/WALKTHROUGH.md`](WALKTHROUGH.md).

### Step 3 — Server-Side `authorized_keys` & `sshd_config`

First verify the target SSH server itself runs OpenSSH 10.7+ (or `openssh-portable` `master`) with `sk-ecdsa-sha2-nistp384@openssh.com` enabled:

```bash
# Run on the target SSH server
sshd -T | grep -E '^(pubkeyacceptedalgorithms|casignaturealgorithms) ' | grep -o 'sk-ecdsa-sha2-nistp384[^, ]*'
```

#### `~/.ssh/authorized_keys` on the Server

Install your Dabao ES384 public key alongside a **backup hardware key** (second Dabao or commercial FIDO2 key) so losing one device never locks you out:

```text
# Enforce both PIN (UV bit) and physical touch (UP bit) on the server side
verify-required sk-ecdsa-sha2-nistp384@openssh.com AAAAInNrLWVjZHNhLXNoYTItbmlzdHAzODRAb3BlbnNzaC5jb20AAAAI... user@dabao-es384

# Always keep a second independent hardware key enrolled!
verify-required sk-ecdsa-sha2-nistp384@openssh.com AAAAInNrLWVjZHNhLXNoYTItbmlzdHAzODRAb3BlbnNzaC5jb20AAAAI... user@backup-es384
```

*(Omit `verify-required` only for keys generated without `-O verify-required` where touch-only UP is intended; never add `no-touch-required` for interactive user accounts.)*

#### `/etc/ssh/sshd_config` (Explicit Allowlisting & SSH Certificates)

On OpenSSH 10.7+ / `-current`, `sk-ecdsa-sha2-nistp384@openssh.com` and `sk-ecdsa-sha2-nistp384-cert-v01@openssh.com` are enabled in the defaults for `PubkeyAcceptedAlgorithms` and `CASignatureAlgorithms`. If your server hardens those directives with an explicit allowlist, include the ES384 `-sk` identifiers:

```sshconfig
# /etc/ssh/sshd_config.d/50-fido2-es384.conf
# Allow hardware ES384 keys (and certificates), plus Ed25519-SK / P-256 fallback if desired
PubkeyAcceptedAlgorithms sk-ecdsa-sha2-nistp384@openssh.com,sk-ecdsa-sha2-nistp384-cert-v01@openssh.com,sk-ssh-ed25519@openssh.com,sk-ecdsa-sha2-nistp256@openssh.com

# Only needed if you use an OpenSSH Certificate Authority backed by hardware ES384 keys
CASignatureAlgorithms sk-ecdsa-sha2-nistp384@openssh.com,ecdsa-sha2-nistp384,ssh-ed25519
```

Validate before reloading `sshd`:

```bash
sudo sshd -t && sudo systemctl reload sshd
```

---

### Step 4 — Roaming Resident Keys, `~/.ssh/config`, and Live `ssh -vvv` Debugging

#### Importing Resident ES384 Keys on a New Machine

Plug Dabao into any workstation running OpenSSH 10.7+ (or `/opt/openssh-es384`) + `libfido2 >= 1.12.0`:

```bash
# Option 1: Load resident keys directly into ssh-agent in RAM (zero stub files on disk)
eval "$(ssh-agent -s)"
ssh-add -K          # prompts for FIDO2 PIN; loads resident ssh:* keys including ecdsa384-sk
ssh-add -L          # confirms sk-ecdsa-sha2-nistp384@openssh.com is loaded

# Option 2: Extract key-handle stubs into ~/.ssh/
mkdir -p ~/.ssh && chmod 700 ~/.ssh
(cd ~/.ssh && ssh-keygen -K)
# Writes id_ecdsa384_sk_rk_<application> and .pub into ~/.ssh/
```

You can also inspect stored OpenSSH resident credentials on Dabao directly via `libfido2`:

```bash
DEV="$(fido2-token -L | awk -F: '/vendor=0x1d50, product=0x6197/{print $1; exit}')"
fido2-token -L -r "$DEV"                   # list relying parties (e.g. ssh:personal-p384)
fido2-token -L -k ssh:personal-p384 "$DEV" # list credentials (shows alg: es384)
```

#### `~/.ssh/config` (Clean Multi-Server Setup)

Note that OpenSSH 10.7+ automatically probes `~/.ssh/id_ecdsa384_sk` as a default `IdentityFile`, but pinning explicit identities with `IdentitiesOnly yes` avoids hitting `MaxAuthTries` when you carry multiple keys:

```sshconfig
Host *
    IdentitiesOnly yes
    AddKeysToAgent yes

# Modern OpenSSH 10.7+ / OpenBSD -current hosts: prefer hardware ES384
Host modern-*.example.com
    IdentityFile ~/.ssh/id_ecdsa384_sk_dabao
    IdentityFile ~/.ssh/id_ecdsa384_sk_backup

# Older Linux servers (OpenSSH 8.2..10.6p2) & git forges until they adopt sk-ecdsa-sha2-nistp384
Host legacy-*.example.com github.com gitlab.com
    IdentityFile ~/.ssh/id_ed25519_sk_dabao
    IdentityFile ~/.ssh/id_ecdsa_sk_dabao
```

#### Live Debugging with `ssh -vvv`

When verifying an ES384 hardware login end to end, run `ssh -vvv user@host` and check these four lines in order:

```text
debug1: Offering public key: /home/user/.ssh/id_ecdsa384_sk_dabao ECDSA-SK SHA256:... explicit authenticator
debug3: send packet: type 50
debug2: we sent a publickey packet, wait for reply
debug3: receive packet: type 60
debug1: Server accepts key: /home/user/.ssh/id_ecdsa384_sk_dabao ECDSA-SK SHA256:... explicit authenticator
debug3: sign_and_send_pubkey: using publickey with SK-ECDSA-SHA2-NISTP384
debug1: start_helper: started pid=... (ssh-sk-helper)
debug3: ssh_sk_sign: provider "internal", key sk-ecdsa-sha2-nistp384@openssh.com, flags 0x05
Enter PIN for ECDSA-SK key /home/user/.ssh/id_ecdsa384_sk_dabao:
Confirm user presence for key ECDSA-SK SHA256:...
debug1: Authentication succeeded (publickey).
```

Key flags to recognize in `ssh -vvv`:
- **`provider "internal"`**: confirms OpenSSH's built-in `sk-usbhid.c` + `libfido2` path is active (no external `SSH_SK_PROVIDER` needed).
- **`flags 0x05`** (`0x01` UP + `0x04` UV): confirms both physical touch and CTAP2 ClientPIN verification were requested (`0x01` = touch only).
- **If the server rejects before prompting for touch** (`send_pubkey_test` returns `type 51` instead of `type 60` or `Skipping ... - not in PubkeyAcceptedAlgorithms`): the remote `sshd` is older than 10.7 or its `PubkeyAcceptedAlgorithms` omits `sk-ecdsa-sha2-nistp384@openssh.com`. Fall back to `ed25519-sk` or `ecdsa-sk` for that host!

---

## 4. Compatibility Matrix & Fleet Fallback Strategy

| OpenSSH `-sk` Type | Wire Algorithm | COSE Alg | Min OpenSSH (Client & Server) | Min `libfido2` | `Dabaoski` Build Requirement | On-Dabao Crypto & Vault Handle | Ecosystem / Forge Support (Dec 2026) |
| --- | --- | :---: | --- | :---: | --- | --- | --- |
| **`ecdsa384-sk`** | `sk-ecdsa-sha2-nistp384@openssh.com` | **`-35`** (ES384) | **OpenSSH `-current` / 10.7+** *(Dec 2026)* | `1.12.0` | **Default ON** in all recipes (`0 B` extra!) | P-384 + **HW ComboHash SHA-384**; `76 B` handle (`tag = 2`) | OpenBSD `-current`, `openssh-portable` `master`; distro packages & GitHub/GitLab adoption still rolling out |
| **`ecdsa-sk`** | `sk-ecdsa-sha2-nistp256@openssh.com` | **`-7`** (ES256) | **OpenSSH 8.2+** *(2020)* | `1.3.0` | **Default ON** in all recipes (`0 B` extra!) | P-256 + **HW ComboHash SHA-256**; `60 B` handle (`tag = 1`) | Universal across Linux/BSD/macOS servers, GitHub, GitLab, Codeberg |
| **`ed25519-sk`** | `sk-ssh-ed25519@openssh.com` | **`-8`** (EdDSA) | **OpenSSH 8.2+** *(2020)* | `1.3.0` | **Opt-in** `dabaoski-ctap-svc/ed25519,dabaoski-crypto-svc/ed25519` (`+58.6 KiB` RRAM) | SW `ed25519-compact`; `60 B` seed handle (`tag = 6`) | Broadly supported on modern Linux/BSD/macOS servers, GitHub, GitLab |

### Recommended Transition Strategy for Mixed Fleets

1. **Lean Recipe A (`ES256 + ES384`, zero `ed25519` bloat):** Enroll an **`ecdsa384-sk`** key for your own OpenSSH 10.7+ / `-current` hosts (bastions, home lab, OpenBSD routers, CNSA-aligned P-384 infrastructure) and keep an **`ecdsa-sk`** (P-256) key on the exact same Dabao for older OpenSSH 8.2–10.6p2 servers and git forges. Both keys work out of the box on minimal Recipe A with **+180.2 KiB** stock RRAM headroom!
2. **Full-Compatibility Recipe B+ (`ES256 + ES384 + Ed25519`):** If your existing infrastructure or git forge accounts already standardize on `ed25519-sk`, build [Recipe B+](DAILY_DRIVER_FIDO2.md#0-recommended-dabaoski-daily-driver-build--flash-profile-recipe-b) — your Dabao then speaks **all three** OpenSSH `-sk` algorithms (`ecdsa384-sk`, `ed25519-sk`, and `ecdsa-sk`) simultaneously while still leaving `> 110 KiB` of stock RRAM headroom.

---

## 5. Related Documentation

- [`docs/DAILY_DRIVER_FIDO2.md`](DAILY_DRIVER_FIDO2.md) — Complete Linux daily-driver setup (Recipe B+, udev rules, PIN management, `dabaoski-monitor`, `pam-u2f`, `systemd-cryptenroll` LUKS2 + `bootwait`).
- [`docs/FEATURES.md`](FEATURES.md) — Cargo feature catalog, HW ComboHash SHA-2 savings, and Recipes A–D.
- [`crates/dabaoski-crypto/README.md`](../crates/dabaoski-crypto/README.md) — ES384 vault architecture, entropy health checks, and post-quantum ML-DSA roadmap.
- [`crates/dabaoski-env/README.md`](../crates/dabaoski-env/README.md) — 44 KiB RRAM capacity math (215 / 204 / 194 ES384 resident keys) and CTAP 2.1 customization flags.
