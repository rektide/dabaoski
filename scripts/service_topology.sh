# shellcheck shell=bash
# Shared by the firmware builder and packager. Each entry is one application
# process; the base Xous services and client libraries are not part of this list.
# shellcheck disable=SC2034 # Both callers use this as their CLI default.
readonly DEFAULT_TOPOLOGY=opt3-pqc
readonly SERVICE_ELF_SUBDIR=riscv32imac-unknown-xous-elf/release
readonly SERVICE_BUILD_MANIFEST=.dabaoski-build

select_services() {
    SERVICES=()
    case "$1" in
        4elf)
            SERVICES=(dabaoski-store-svc dabaoski-presence-svc)
            ;;
        opt3|opt3-pqc)
            SERVICES=(dabao-ctl-svc dabao-indicator-svc dabaoski-hid-svc
                      dabaoski-presence-svc dabaoski-store-svc)
            ;;
        *)
            echo "error: invalid --topology '$1' (expected 4elf, opt3, or opt3-pqc)" >&2
            return 2
            ;;
    esac
    SERVICES+=(dabaoski-crypto-svc)
    if [[ "$1" == opt3-pqc ]]; then
        SERVICES+=(dabaoski-pqc-svc)
    fi
    SERVICES+=(dabaoski-ctap-svc)
}

lock_service_elfs() {
    local mode="$1" elf_dir="$2" lock_fd
    # Keep the directory descriptor open for the lifetime of the script.
    exec {lock_fd}<"$elf_dir"
    flock "$mode" "$lock_fd"
}

require_service_elfs() {
    local elf
    for elf in "$@"; do
        if [[ ! -f "$elf" || ! -s "$elf" ]]; then
            echo "error: missing or empty service ELF: $elf" >&2
            return 1
        fi
    done
}

service_build_manifest() (
    CDPATH='' cd -- "$2" || exit 1
    printf '%s\n' "$1"
    sha256sum -- "${SERVICES[@]}"
)
