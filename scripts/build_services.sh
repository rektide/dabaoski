#!/usr/bin/env bash
# Build all le-baoski RV32IMAC Xous services using one of 3 size profiles:
#   --profile c0  Pinned 1.100.1 prebuilt sysroot + panic=abort (~733 KiB dual-signed)
#   --profile c2  -Z build-std=std,panic_abort + optimize_for_size (~513 KiB, full panic msgs — best for debugging)
#   --profile c3  C2 + -Z panic-immediate-abort (~353 KiB, 16 KiB service floor — best for running devices!)
#
# Automatically strips lazy `emcc` shims from PATH and resolves rust-src vendor
# crates offline when building with -Z build-std.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROFILE="c3"
TOOLCHAIN=""
TARGET_DIR=""
OFFLINE=0
FEATURES="baosk-ctap-svc/bao1x,baosk-ctap-svc/board-dabao,baosk-crypto-svc/bao1x,baosk-crypto-svc/board-dabao,baosk-store-svc/board-dabao,baosk-presence-svc/board-dabao"
EXTRA_CARGO_ARGS=()

usage() {
  cat <<'EOF'
Usage: scripts/build_services.sh [OPTIONS] [-- EXTRA_CARGO_ARGS...]

Builds all le-baoski RV32IMAC Xous services for Dabao.

Options:
  --profile <c0|c2|c3>   Size/panic profile (default: c3)
                           c0: prebuilt 1.100.1 sysroot, panic=abort (~733 KiB)
                           c2: -Z build-std + optimize_for_size, panic=abort (~513 KiB, full panic msgs)
                           c3: C2 + -Z panic-immediate-abort (~353 KiB, ideal for running devices)
  --toolchain <TC>       Rustup toolchain override (default: 1.100.1 for c0, nightly for c2/c3)
  --features <LIST>      Comma-separated Cargo features for services/Cargo.toml
  --target-dir <DIR>     Custom CARGO_TARGET_DIR
  --offline              Pass --offline and auto-patch rust-src vendored std crates
  -h, --help             Show this help
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --profile)    PROFILE="$2"; shift 2 ;;
    --toolchain)  TOOLCHAIN="$2"; shift 2 ;;
    --features)   FEATURES="$2"; shift 2 ;;
    --target-dir) TARGET_DIR="$2"; shift 2 ;;
    --offline)    OFFLINE=1; shift ;;
    -h|--help)    usage; exit 0 ;;
    --)           shift; EXTRA_CARGO_ARGS+=("$@"); break ;;
    *)            echo "error: unknown option: $1" >&2; usage >&2; exit 2 ;;
  esac
done

case "$PROFILE" in
  c0) [[ -z "$TOOLCHAIN" ]] && TOOLCHAIN="1.100.1" ;;
  c2|c3) [[ -z "$TOOLCHAIN" ]] && TOOLCHAIN="nightly" ;;
  *) echo "error: invalid --profile '$PROFILE' (expected c0, c2, or c3)" >&2; exit 2 ;;
esac

# Filter any PATH entry containing an `emcc` executable (prevents libc <= 0.2.174
# build.rs from stalling on lazy `mise x emsdk@latest` shims).
sanitize_path() {
  local clean=() dir
  IFS=':' read -ra dirs <<< "$PATH"
  for dir in "${dirs[@]}"; do
    [[ -z "$dir" ]] && continue
    if [[ "$dir" != "/usr/bin" && "$dir" != "/bin" && -x "$dir/emcc" ]]; then
      continue
    fi
    clean+=("$dir")
  done
  (IFS=':'; echo "${clean[*]}")
}

SAFE_PATH="$(sanitize_path)"
export PATH="$SAFE_PATH"
export SKIP_TOOLKIT_INSTALL=1

if [[ -n "$TARGET_DIR" ]]; then
  export CARGO_TARGET_DIR="$TARGET_DIR"
fi

CARGO_CMD=(
  cargo "+$TOOLCHAIN" build
  --manifest-path "$REPO_ROOT/services/Cargo.toml"
  --release
  --target riscv32imac-unknown-xous-elf
  --no-default-features
  --features "$FEATURES"
)

if [[ "$OFFLINE" -eq 1 ]]; then
  CARGO_CMD+=(--offline)
fi

if [[ "$PROFILE" == "c0" ]]; then
  export CARGO_PROFILE_RELEASE_PANIC="abort"
else
  SYSROOT="$(rustc "+$TOOLCHAIN" --print sysroot)"
  VENDOR_DIR="$SYSROOT/lib/rustlib/src/rust/library/vendor"
  if [[ ! -d "$SYSROOT/lib/rustlib/src/rust/library" ]]; then
    echo "error: rust-src is not installed for toolchain '$TOOLCHAIN'." >&2
    echo "Run: rustup component add rust-src --toolchain $TOOLCHAIN" >&2
    exit 1
  fi

  # Enable -Z flags cleanly if user picked a stable/1.100.1 toolchain with rust-src
  if [[ "$TOOLCHAIN" != nightly* ]]; then
    export RUSTC_BOOTSTRAP=1
  fi

  CARGO_CMD+=(
    -Z build-std=std,panic_abort
    -Z build-std-features=optimize_for_size
  )

  if [[ "$PROFILE" == "c3" ]]; then
    export CARGO_PROFILE_RELEASE_PANIC="immediate-abort"
    CARGO_CMD+=(-Z panic-immediate-abort)
  else
    export CARGO_PROFILE_RELEASE_PANIC="abort"
  fi

  # Auto-patch vendored std crates so offline -Z build-std works without registry cache hits
  if [[ -d "$VENDOR_DIR" ]]; then
    for crate in dlmalloc unwinding rustc-literal-escaper; do
      match="$(find "$VENDOR_DIR" -maxdepth 1 -type d -name "${crate}-*" | sort | tail -n 1)"
      if [[ -n "$match" ]]; then
        CARGO_CMD+=(--config "patch.crates-io.${crate}.path=\"$match\"")
      fi
    done
  fi
fi

if [[ ${#EXTRA_CARGO_ARGS[@]} -gt 0 ]]; then
  CARGO_CMD+=("${EXTRA_CARGO_ARGS[@]}")
fi

echo "[build_services] profile=$PROFILE toolchain=$TOOLCHAIN panic=$CARGO_PROFILE_RELEASE_PANIC"
exec "${CARGO_CMD[@]}"
