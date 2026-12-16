#!/usr/bin/env bash
# Package Dabaoski RV32IMAC Xous services into a signed, verified
# multi-ELF detached `apps.uf2` for Baochip Dabao (`xous-core@ce9a96e16`).
#
# Key safeguards built into this wrapper:
#   1. `emcc` / `libc 0.2.174` `build.rs` guard:
#      Filters lazy `emcc` shims out of `PATH` before invoking Cargo.
#   2. PQ signing flag guard:
#      Fails fast if `xous-sign-image` lacks `--pq-key`.
#   3. Multi-ELF `0x1000` alignment fix & ascending `align_off` sorting:
#      Uses `xous-create-detached-app --detached-offset 2494464` (`0x261000`),
#      sorts ELFs in ascending `align_off` order (`0x0f4` before `0x0f8`) to
#      avoid 4,092 B phase-wrap waste per transition, and verifies every `IniF`
#      load offset with `scripts/dabao_flash.py verify`.
#   4. Safe disk-backed output root:
#      Outputs to `.test-agent/hil/` by default (never `/tmp`).

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

XOUS_CORE_DIR="${XOUS_CORE_DIR:-}"
ELF_DIR="$REPO_ROOT/services/target/riscv32imac-unknown-xous-elf/release"
OUT_DIR="$REPO_ROOT/.test-agent/hil"
OUT_NAME="apps"
TOPOLOGY="4elf"
CUSTOM_SERVICES=""
BUILD_TOOLS=0
SKIP_VERIFY=0
TOOLCHAIN="${RUSTUP_TOOLCHAIN_OVERRIDE:-+1.100.1}"

usage() {
    cat <<'EOF'
Usage: scripts/package_apps.sh [OPTIONS]

Packages built RV32IMAC Xous service ELFs into a dual-signed, IniF-verified
multi-ELF Dabao apps.uf2 (automatically sorted by ascending ELF align_off).

Options:
  --topology <4elf|opt3|opt3-pqc>  Service topology to package (default: 4elf)
                                     4elf:     dabaoski-store-svc, dabaoski-presence-svc, dabaoski-crypto-svc, dabaoski-ctap-svc
                                     opt3:     7 Option 3 services (+ dabao-ctl, dabao-indicator, dabaoski-hid)
                                     opt3-pqc: 8 Option 3 services (+ isolated dabaoski-pqc-svc ML-DSA vault)
  --services <CSV>                 Explicit comma-separated ELF names (overrides --topology)
  --xous-core <DIR>                Path to matching xous-core@ce9a96e16 checkout
  --elf-dir <DIR>                  Directory containing built RV32IMAC service ELFs
                                   (default: services/target/riscv32imac-unknown-xous-elf/release)
  --out-dir <DIR>                  Output directory for presign/signed .img and .uf2
                                   (default: .test-agent/hil)
  --out-name <NAME>                Output stem without extension (default: apps -> apps.uf2)
  --build-tools                    Force rebuilding xous-create-detached-app and xous-sign-image
  --skip-verify                    Skip offline `scripts/dabao_flash.py verify` check
  -h, --help                       Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --topology)
            TOPOLOGY="$2"
            shift 2
            ;;
        --services)
            CUSTOM_SERVICES="$2"
            shift 2
            ;;
        --xous-core)
            XOUS_CORE_DIR="$2"
            shift 2
            ;;
        --elf-dir)
            ELF_DIR="$2"
            shift 2
            ;;
        --out-dir)
            OUT_DIR="$2"
            shift 2
            ;;
        --out-name)
            OUT_NAME="$2"
            shift 2
            ;;
        --build-tools)
            BUILD_TOOLS=1
            shift
            ;;
        --skip-verify)
            SKIP_VERIFY=1
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "error: unknown option: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
done

# Locate matching xous-core@ce9a96e16 checkout.
if [[ -z "$XOUS_CORE_DIR" ]]; then
    for candidate in \
        "$HOME/src/xous-core" \
        "$HOME/src/xous-core-rram" \
        "$HOME/archive/betrusted-io/xous-core"; do
        if [[ -d "$candidate/tools" && -f "$candidate/devkey/dev.key" ]]; then
            XOUS_CORE_DIR="$candidate"
            break
        fi
    done
fi

if [[ -z "$XOUS_CORE_DIR" || ! -d "$XOUS_CORE_DIR" ]]; then
    echo "error: xous-core@ce9a96e16 checkout not found." >&2
    echo "       Pass --xous-core /path/to/xous-core or export XOUS_CORE_DIR." >&2
    exit 1
fi

XOUS_CORE_DIR="$(cd "$XOUS_CORE_DIR" && pwd)"

sanitize_path_without_emcc() {
    local old_path="$1"
    local new_path=""
    local filtered=()
    local IFS=':'
    local dir
    for dir in $old_path; do
        [[ -z "$dir" ]] && continue
        if [[ -x "$dir/emcc" && "$dir" != "/usr/bin" && "$dir" != "/bin" ]]; then
            filtered+=("$dir")
            continue
        fi
        if [[ -z "$new_path" ]]; then
            new_path="$dir"
        else
            new_path="$new_path:$dir"
        fi
    done
    if [[ ${#filtered[@]} -gt 0 ]]; then
        echo "[package_apps] emcc guard: filtered PATH dir(s) containing emcc: ${filtered[*]}" >&2
    fi
    printf '%s\n' "$new_path"
}

find_tool_bin() {
    local name="$1"
    for profile in release debug; do
        if [[ -x "$XOUS_CORE_DIR/target/$profile/$name" ]]; then
            printf '%s\n' "$XOUS_CORE_DIR/target/$profile/$name"
            return 0
        fi
    done
    return 1
}

CREATE_DETACHED="$(find_tool_bin xous-create-detached-app || true)"
SIGN_IMAGE="$(find_tool_bin xous-sign-image || true)"

if [[ "$BUILD_TOOLS" -eq 1 || -z "$CREATE_DETACHED" || -z "$SIGN_IMAGE" ]]; then
    SAFE_PATH="$(sanitize_path_without_emcc "$PATH")"
    if PATH="$SAFE_PATH" command -v emcc >/dev/null 2>&1; then
        echo "warning: emcc is still on PATH at $(PATH="$SAFE_PATH" command -v emcc); libc 0.2.174 build.rs may invoke it." >&2
    fi
    echo "[package_apps] Building xous-create-detached-app and xous-sign-image in $XOUS_CORE_DIR (emcc-sanitized PATH)..."
    (
        cd "$XOUS_CORE_DIR"
        PATH="$SAFE_PATH" cargo "$TOOLCHAIN" build --release -p xous-sign-image -p xous-create-detached-app
    )
    CREATE_DETACHED="$(find_tool_bin xous-create-detached-app || true)"
    SIGN_IMAGE="$(find_tool_bin xous-sign-image || true)"
fi

if [[ -z "$CREATE_DETACHED" || ! -x "$CREATE_DETACHED" ]]; then
    echo "error: xous-create-detached-app binary not found in $XOUS_CORE_DIR/target/{release,debug}" >&2
    exit 1
fi

if [[ -z "$SIGN_IMAGE" || ! -x "$SIGN_IMAGE" ]]; then
    echo "error: xous-sign-image binary not found in $XOUS_CORE_DIR/target/{release,debug}" >&2
    exit 1
fi

# Fail fast if xous-sign-image lacks `--pq-key` (wrong xous-core revision or stale tool).
if ! "$SIGN_IMAGE" --help 2>&1 | grep -q -- '--pq-key'; then
    echo "error: $SIGN_IMAGE does not support --pq-key (required for xous-core@ce9a96e16 Bao1x PQ dual signing)." >&2
    echo "       Rebuild xous-sign-image from xous-core@ce9a96e16 with --build-tools (and emcc filtered from PATH)." >&2
    exit 1
fi

for key_file in devkey/dev.key devkey/dev-pq.key devkey/dev-pq.cache; do
    if [[ ! -f "$XOUS_CORE_DIR/$key_file" ]]; then
        echo "error: missing signing asset: $XOUS_CORE_DIR/$key_file" >&2
        exit 1
    fi
done

SERVICES=()
if [[ -n "$CUSTOM_SERVICES" ]]; then
    IFS=',' read -ra SERVICES <<< "$CUSTOM_SERVICES"
else
    case "$TOPOLOGY" in
        4elf)
            SERVICES=(
                dabaoski-store-svc
                dabaoski-presence-svc
                dabaoski-crypto-svc
                dabaoski-ctap-svc
            )
            ;;
        opt3)
            SERVICES=(
                dabao-ctl-svc
                dabao-indicator-svc
                dabaoski-hid-svc
                dabaoski-presence-svc
                dabaoski-store-svc
                dabaoski-crypto-svc
                dabaoski-ctap-svc
            )
            ;;
        opt3-pqc)
            SERVICES=(
                dabao-ctl-svc
                dabao-indicator-svc
                dabaoski-hid-svc
                dabaoski-presence-svc
                dabaoski-store-svc
                dabaoski-crypto-svc
                dabaoski-pqc-svc
                dabaoski-ctap-svc
            )
            ;;
        *)
            echo "error: invalid --topology '$TOPOLOGY' (expected 4elf, opt3, or opt3-pqc)" >&2
            exit 2
            ;;
    esac
fi

ELF_PATHS=()
for svc in "${SERVICES[@]}"; do
    if [[ ! -f "$ELF_DIR/$svc" ]]; then
        echo "error: missing built service ELF: $ELF_DIR/$svc" >&2
        echo "       Build services first with scripts/build_services.sh --topology $TOPOLOGY ..." >&2
        exit 1
    fi
    ELF_PATHS+=("$ELF_DIR/$svc")
done

# Sort ELFs in ascending `IniF` `align_off` order (`0x0f4` before `0x0f8`) to
# eliminate unnecessary 4,092-byte alignment phase-wrap padding across ELFs.
SORTED_ELFS=()
while IFS=$'\t' read -r align_hex elf_path; do
    [[ -z "$elf_path" ]] && continue
    echo "[package_apps] IniF order: $(basename "$elf_path") (align_off=0x$align_hex)"
    SORTED_ELFS+=("$elf_path")
done < <(python3 - "${ELF_PATHS[@]}" <<'PY'
import os, struct, sys

def elf_align_off(path: str) -> int:
    with open(path, "rb") as f:
        data = f.read()
    if len(data) < 52 or data[:4] != b"\x7fELF" or data[4] != 1:
        return 0
    e_shoff = struct.unpack_from("<I", data, 32)[0]
    e_shentsize, e_shnum = struct.unpack_from("<HH", data, 46)
    min_addr = None
    for i in range(e_shnum):
        off = e_shoff + i * e_shentsize
        if off + 40 > len(data):
            break
        _sh_name, sh_type, sh_flags, sh_addr, _sh_off, sh_size = struct.unpack_from("<IIIIII", data, off)
        # SHT_PROGBITS (1) with SHF_ALLOC (2) and non-zero size -> first loaded section (.rodata)
        if sh_type == 1 and (sh_flags & 2) != 0 and sh_size > 0:
            if min_addr is None or sh_addr < min_addr:
                min_addr = sh_addr
    return (min_addr & 0xFFF) if min_addr is not None else 0

items = [(elf_align_off(p), idx, p) for idx, p in enumerate(sys.argv[1:])]
items.sort(key=lambda t: (t[0], t[1]))
for aoff, _, p in items:
    print(f"{aoff:03x}\t{p}")
PY
)

mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"

PRESIGN_IMG="$OUT_DIR/${OUT_NAME}-presign.img"
SIGNED_IMG="$OUT_DIR/${OUT_NAME}.img"
SIGNED_UF2="$OUT_DIR/${OUT_NAME}.uf2"

INIF_ARGS=()
for elf in "${SORTED_ELFS[@]}"; do
    INIF_ARGS+=(--inif "$elf")
done

echo "[package_apps] Creating detached ${#SORTED_ELFS[@]}-ELF image (topology=$TOPOLOGY, --detached-offset 2494464)..."
"$CREATE_DETACHED" "$PRESIGN_IMG" \
    --detached-offset 2494464 \
    "${INIF_ARGS[@]}"

echo "[package_apps] Dual-signing (Ed25519 + SLH-DSA) with $SIGN_IMAGE..."
(
    cd "$XOUS_CORE_DIR"
    "$SIGN_IMAGE" \
        --kernel-image "$PRESIGN_IMG" \
        --kernel-key "$XOUS_CORE_DIR/devkey/dev.key" \
        --kernel-output "$SIGNED_IMG" \
        --min-xous-ver v0.9.8-791 \
        --sig-length 768 \
        --with-jump \
        --bao1x \
        --function-code app \
        --pq-key "$XOUS_CORE_DIR/devkey/dev-pq.key" \
        --pq-key-cache "$XOUS_CORE_DIR/devkey/dev-pq.cache"
)

if [[ ! -f "$SIGNED_UF2" ]]; then
    echo "error: expected UF2 output not created: $SIGNED_UF2" >&2
    exit 1
fi

if [[ "$SKIP_VERIFY" -eq 0 ]]; then
    echo "[package_apps] Verifying IniF offsets via scripts/dabao_flash.py verify..."
    python3 "$REPO_ROOT/scripts/dabao_flash.py" verify "$SIGNED_UF2"
fi

ls -lh "$SIGNED_IMG" "$SIGNED_UF2"
