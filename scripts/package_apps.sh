#!/usr/bin/env bash
# Package all four le-baoski RV32IMAC Xous services into a signed, verified
# multi-ELF detached `apps.uf2` for Baochip Dabao (`xous-core@ce9a96e16`).
#
# Key safeguards built into this wrapper:
#   1. `emcc` / `libc 0.2.174` `build.rs` guard:
#      `libc 0.2.174`'s build script probes `emcc -dumpversion` even on native
#      Linux host builds of `xous-sign-image` / `xous-create-detached-app`.
#      If a lazy shim (e.g., `/usr/local/bin/emcc` invoking `mise x emsdk@latest`
#      or `~/.local/share/mise/shims/emcc`) is on `PATH`, the build hangs trying
#      to fetch `emsdk` or fails offline. This script filters any directory
#      containing an `emcc` wrapper out of `PATH` before invoking Cargo.
#   2. PQ signing flag guard:
#      Fails fast if `xous-sign-image` does not support `--pq-key` (required for
#      Bao1x Ed25519 + SLH-DSA dual signing in `xous-core@ce9a96e16`).
#   3. Multi-ELF `0x1000` alignment fix:
#      Uses `xous-create-detached-app --detached-offset 2494464` (`0x261000`)
#      and verifies every `IniF` load offset with `scripts/dabao_flash.py verify`.
#   4. Safe disk-backed output root:
#      Outputs to `.test-agent/hil/` by default (never `/tmp`).

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

XOUS_CORE_DIR="${XOUS_CORE_DIR:-}"
ELF_DIR="$REPO_ROOT/services/target/riscv32imac-unknown-xous-elf/release"
OUT_DIR="$REPO_ROOT/.test-agent/hil"
OUT_NAME="apps"
BUILD_TOOLS=0
SKIP_VERIFY=0
TOOLCHAIN="${RUSTUP_TOOLCHAIN_OVERRIDE:-+1.100.1}"

usage() {
    cat <<'EOF'
Usage: scripts/package_apps.sh [OPTIONS]

Packages baosk-store-svc, baosk-presence-svc, baosk-crypto-svc, and
baosk-ctap-svc into a signed, IniF-verified multi-ELF Dabao apps.uf2.

Options:
  --xous-core <DIR>   Path to matching xous-core@ce9a96e16 checkout
                      (or set XOUS_CORE_DIR; auto-probes ~/src/xous-core and
                      ~/archive/betrusted-io/xous-core)
  --elf-dir <DIR>     Directory containing the 4 built RV32IMAC service ELFs
                      (default: services/target/riscv32imac-unknown-xous-elf/release)
  --out-dir <DIR>     Output directory for presign/signed .img and .uf2
                      (default: .test-agent/hil)
  --out-name <NAME>   Output stem without extension (default: apps -> apps.uf2)
  --build-tools       Force rebuilding xous-create-detached-app and xous-sign-image
                      with an emcc-sanitized PATH before packaging
  --skip-verify       Skip offline `scripts/dabao_flash.py verify` check
  -h, --help          Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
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

# Guard against the `libc 0.2.174` build.rs `emcc -dumpversion` trap by
# filtering any PATH entry containing an `emcc` executable (such as
# `/usr/local/bin/emcc` or `~/.local/share/mise/shims/emcc`) while preserving
# core system directories (`/usr/bin`, `/bin`) and `~/.cargo/bin`.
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

SERVICES=(
    baosk-store-svc
    baosk-presence-svc
    baosk-crypto-svc
    baosk-ctap-svc
)

for svc in "${SERVICES[@]}"; do
    if [[ ! -f "$ELF_DIR/$svc" ]]; then
        echo "error: missing built service ELF: $ELF_DIR/$svc" >&2
        echo "       Build services first with cargo +1.100.1 build --manifest-path services/Cargo.toml --release --target riscv32imac-unknown-xous-elf ..." >&2
        exit 1
    fi
done

mkdir -p "$OUT_DIR"

PRESIGN_IMG="$OUT_DIR/${OUT_NAME}-presign.img"
SIGNED_IMG="$OUT_DIR/${OUT_NAME}.img"
SIGNED_UF2="$OUT_DIR/${OUT_NAME}.uf2"

echo "[package_apps] Creating detached multi-ELF image (--detached-offset 2494464)..."
"$CREATE_DETACHED" "$PRESIGN_IMG" \
    --detached-offset 2494464 \
    --inif "$ELF_DIR/baosk-store-svc" \
    --inif "$ELF_DIR/baosk-presence-svc" \
    --inif "$ELF_DIR/baosk-crypto-svc" \
    --inif "$ELF_DIR/baosk-ctap-svc"

echo "[package_apps] Dual-signing (Ed25519 + SLH-DSA) with $SIGN_IMAGE..."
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

if [[ ! -f "$SIGNED_UF2" ]]; then
    echo "error: expected UF2 output not created: $SIGNED_UF2" >&2
    exit 1
fi

if [[ "$SKIP_VERIFY" -eq 0 ]]; then
    echo "[package_apps] Verifying IniF offsets via scripts/dabao_flash.py verify..."
    python3 "$REPO_ROOT/scripts/dabao_flash.py" verify "$SIGNED_UF2"
fi

ls -lh "$SIGNED_UF2"
