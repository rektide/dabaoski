#!/usr/bin/env bash
# Build Dabaoski RV32IMAC Xous services using one of 3 size profiles and
# selectable service topologies:
#   --profile c0  Pinned 1.100.1 prebuilt sysroot + panic=abort (~733 KiB 4-ELF)
#   --profile c2  -Z build-std=std,panic_abort + optimize_for_size (~513 KiB 4-ELF, full panic msgs)
#   --profile c3  C2 + -Z panic-immediate-abort (~353 KiB 4-ELF / 16 KiB service floor)
#
#   --topology 4elf      Classic 4-service topology (store, presence, crypto, ctap)
#   --topology opt3      Option 3 7-service max-isolation + reusable Dabao platform
#                        (dabao-ctl, dabao-indicator, dabaoski-hid, dabaoski-presence,
#                         dabaoski-store, dabaoski-crypto, dabaoski-ctap)
#   --topology opt3-pqc  Option 3 8-service topology (+ isolated dabaoski-pqc-svc ML-DSA vault)
#
# Automatically strips lazy `emcc` shims from PATH and resolves rust-src vendor
# crates offline when building with -Z build-std.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROFILE="c3"
TOPOLOGY="4elf"
TOOLCHAIN=""
TARGET_DIR=""
OFFLINE=0
KEYSIZE=0
FEATURES=""
EXTRA_CARGO_ARGS=()

usage() {
  cat <<'EOF'
Usage: scripts/build_services.sh [OPTIONS] [-- EXTRA_CARGO_ARGS...]

Builds Dabaoski RV32IMAC Xous services for Baochip Dabao.

Options:
  --profile <c0|c2|c3>             Size/panic profile (default: c3)
                                     c0: prebuilt 1.100.1 sysroot, panic=abort
                                     c2: -Z build-std + optimize_for_size, panic=abort (full panic msgs)
                                     c3: C2 + -Z panic-immediate-abort (16 KiB service floor)
  --topology <4elf|opt3|opt3-pqc>  Service topology (default: 4elf)
                                     4elf:     4 classic services (store, presence, crypto, ctap)
                                     opt3:     7 Option 3 services (+ dabao-ctl, dabao-indicator, dabaoski-hid)
                                     opt3-pqc: 8 Option 3 services (+ isolated dabaoski-pqc-svc ML-DSA vault)
  --toolchain <TC>                 Rustup toolchain override (default: 1.100.1 for c0, nightly for c2/c3)
  --features <LIST>                Override comma-separated Cargo features for services/Cargo.toml
  --keysize                        Opt-in 256 KiB RRAM partition (slots 1536..9728; requires xous-core-keysize xous.uf2; default: OFF)
  --target-dir <DIR>               Custom CARGO_TARGET_DIR
  --offline                        Pass --offline and auto-patch rust-src vendored std crates
  -h, --help                       Show this help
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --profile)    PROFILE="$2"; shift 2 ;;
    --topology)   TOPOLOGY="$2"; shift 2 ;;
    --toolchain)  TOOLCHAIN="$2"; shift 2 ;;
    --features)   FEATURES="$2"; shift 2 ;;
    --keysize)    KEYSIZE=1; shift ;;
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

PACKAGES=()
DEFAULT_FEATURES=""
case "$TOPOLOGY" in
  4elf)
    PACKAGES=(
      dabaoski-store-svc
      dabaoski-presence-svc
      dabaoski-crypto-svc
      dabaoski-ctap-svc
    )
    DEFAULT_FEATURES="dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-crypto-svc/bao1x,dabaoski-crypto-svc/board-dabao,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao"
    ;;
  opt3)
    PACKAGES=(
      dabao-ctl-svc
      dabao-indicator-svc
      dabaoski-hid-svc
      dabaoski-presence-svc
      dabaoski-store-svc
      dabaoski-crypto-svc
      dabaoski-ctap-svc
    )
    DEFAULT_FEATURES="dabao-ctl-svc/board-dabao,dabao-ctl-svc/level-tuning,dabao-ctl-svc/wire-postcard,dabao-ctl-svc/serial-rx,dabao-ctl-svc/serial-reboot,dabao-indicator-svc/indicator-ctl-mirror,dabaoski-hid-svc/board-dabao,dabaoski-hid-svc/signal-hid-keepalive,dabaoski-hid-svc/delegated-ctl,dabaoski-presence-svc/board-dabao,dabaoski-presence-svc/delegated-tuning,dabaoski-store-svc/board-dabao,dabaoski-crypto-svc/bao1x,dabaoski-crypto-svc/board-dabao,dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao-opt3"
    ;;
  opt3-pqc)
    PACKAGES=(
      dabao-ctl-svc
      dabao-indicator-svc
      dabaoski-hid-svc
      dabaoski-presence-svc
      dabaoski-store-svc
      dabaoski-crypto-svc
      dabaoski-pqc-svc
      dabaoski-ctap-svc
    )
    DEFAULT_FEATURES="dabao-ctl-svc/board-dabao,dabao-ctl-svc/level-tuning,dabao-ctl-svc/wire-postcard,dabao-ctl-svc/serial-rx,dabao-ctl-svc/serial-reboot,dabao-indicator-svc/indicator-ctl-mirror,dabaoski-hid-svc/board-dabao,dabaoski-hid-svc/signal-hid-keepalive,dabaoski-hid-svc/delegated-ctl,dabaoski-presence-svc/board-dabao,dabaoski-presence-svc/delegated-tuning,dabaoski-store-svc/board-dabao,dabaoski-crypto-svc/bao1x,dabaoski-crypto-svc/board-dabao,dabaoski-pqc-svc/board-dabao,dabaoski-pqc-svc/delegated-ctl,dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao-opt3,dabaoski-ctap-svc/pqc-vault"
    ;;
  *)
    echo "error: invalid --topology '$TOPOLOGY' (expected 4elf, opt3, or opt3-pqc)" >&2
    exit 2
    ;;
esac

if [[ -z "$FEATURES" ]]; then
  FEATURES="$DEFAULT_FEATURES"
fi

if [[ "$KEYSIZE" -eq 1 ]]; then
  FEATURES="${FEATURES},dabaoski-xous-keystore/keysize-256k,dabaoski-ctap-svc/keysize-256k"
fi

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

for pkg in "${PACKAGES[@]}"; do
  CARGO_CMD+=(-p "$pkg")
done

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

KEYSIZE_LABEL="stock-44k"
if [[ "$KEYSIZE" -eq 1 ]]; then
  KEYSIZE_LABEL="keysize-256k"
fi

echo "[build_services] topology=$TOPOLOGY profile=$PROFILE keysize=$KEYSIZE_LABEL toolchain=$TOOLCHAIN panic=$CARGO_PROFILE_RELEASE_PANIC packages=(${PACKAGES[*]})"
exec "${CARGO_CMD[@]}"
