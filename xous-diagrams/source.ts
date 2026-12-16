// Source coordinates are relative to the named Git tree, including OpenSK.
export const trees = {
  L: ["Da Baoski firmware", "f9d848c75e1d5e3619d84c6b24405c5564614b22"],
  X: ["betrusted-io/xous-core", "ce9a96e16c18aaff69a3a17635c177c3e4026df6"],
  O: ["djmdjm/OpenSK", "46a7593d853eb9c31f2380a177610bac229c27b6"],
  W: ["Da Baoski · working snapshot", "33c4cb68df09bb39d78469f6341f8161e03b26db"],
}

export const scopeRefs = "features:94-104 cargo:18-34 profile:8-12 pprofile:26-43 newcargo:18-34 newsc:53-99 newvc:288-312 uc:173-188 board:461-481 env:1278-1340 env:1343-1375"

const files: Record<string, string> = {
  ct: "L services/baosk-ctap-svc/src/main.rs",
  profile: "L services/baosk-ctap-svc/Cargo.toml",
  pprofile: "L services/baosk-presence-svc/Cargo.toml",
  features: "L docs/FEATURES.md",
  board: "L docs/BUILD_AND_FLASH.md",
  env: "L crates/baosk-env/src/lib.rs",
  policy: "L crates/baosk-env/src/customization.rs",
  rng: "L crates/baosk-env/src/rng.rs",
  pm: "L services/baosk-presence-svc/src/main.rs",
  pc: "L services/baosk-presence-svc/src/lib.rs",
  ph: "L services/baosk-presence-svc/src/hardware.rs",
  pa: "L crates/baosk-presence/src/api.rs",
  pl: "L crates/baosk-presence/src/lib.rs",
  filter: "L crates/baosk-presence/src/logic.rs",
  sm: "L services/baosk-store-svc/src/main.rs",
  sc: "L services/baosk-store-svc/src/lib.rs",
  sa: "L crates/baosk-store/src/api.rs",
  sealed: "L crates/baosk-store/src/crypto.rs",
  kv: "L crates/baosk-store/src/wasefire.rs",
  layout: "L crates/baosk-store/src/layout.rs",
  vm: "L services/baosk-crypto-svc/src/main.rs",
  vc: "L services/baosk-crypto-svc/src/lib.rs",
  va: "L crates/baosk-crypto/src/api.rs",
  vault: "L crates/baosk-crypto/src/vault.rs",
  trait: "L crates/baosk-crypto/src/opensk_impl.rs",
  health: "L crates/baosk-crypto/src/lib.rs",
  oracle: "L services/baosk-xous-keystore/src/lib.rs",
  trng: "L services/baosk-xous-trng/src/lib.rs",
  sha: "L services/baosk-xous-sha2/src/device.rs",
  newvc: "W services/baosk-crypto-svc/src/lib.rs",
  newsc: "W services/baosk-store-svc/src/lib.rs",
  cargo: "L services/Cargo.toml",
  newcargo: "W services/Cargo.toml",
  dabao: "X xtask/src/main.rs",
  names: "X services/xous-names/src/main.rs",
  kernel: "X kernel/src/services.rs",
  syscall: "X kernel/src/syscall.rs",
  mmu: "X kernel/src/arch/riscv/mem.rs",
  irq: "X kernel/src/irq.rs",
  envelope: "X xous-rs/src/definitions/messages/envelope.rs",
  message: "X xous-rs/src/definitions/messages/mod.rs",
  usb: "X services/usb-bao1x/src/main.rs",
  hw: "X services/usb-bao1x/src/hw.rs",
  ua: "X services/usb-bao1x/src/api.rs",
  uc: "X services/usb-bao1x/src/lib.rs",
  hal: "X services/bao1x-hal-service/src/main.rs",
  noise: "X services/bao1x-hal-service/src/servers/trng.rs",
  bio: "X libs/bio-lib/src/captouch.rs",
  bioc: "X libs/bao1x-hal/src/bio.rs",
  ks: "X services/keystore/src/lib.rs",
  timer: "X services/xous-ticktimer/src/main.rs",
  alarm: "X services/xous-ticktimer/src/platform/bao1x/implementation.rs",
  ctap: "O ctap/mod.rs",
  opensk: "O lib.rs",
  hid: "O ctap/hid/mod.rs",
  main: "O ctap/main_hid.rs",
  status: "O ctap/status_code.rs",
  cmd: "O ctap/command.rs",
  cred: "O ctap/credential_store.rs",
  persist: "O api/persist.rs",
  keys: "O api/persist/keys.rs",
  helper: "O api/key_store.rs",
  pk: "O api/private_key.rs",
}

export function receipt(ref: string) {
  const [key, range] = ref.split(":")
  const [tree, relative] = files[key].split(" ") as [keyof typeof trees, string]
  const [repo, revision] = trees[tree]
  const path = tree === "O" ? `libraries/opensk/src/${relative}` : relative
  const [start, end] = range.split("-").map(Number)
  if (!(end >= start && start > 0)) throw Error(ref)
  const url = repo.includes("/") ? `https://github.com/${repo}/blob/${revision}/${path}#L${start}-L${end}` : ""
  return { tree, revision, path, start, end, url }
}
