#!/usr/bin/env python3
"""CTAPHID INIT/PING and CTAP2.1 ES256/ES384 verifier for Dabaoski on Baochip Dabao (1d50:6197).

Modes:
  ctap_verify.py ping                     # Raw /dev/hidraw CTAPHID INIT + PING (zero extra deps)
  ctap_verify.py ctap2-make <state.json>  # MakeCredential (ES256 & ES384, rk=True) + verified GetAssertion
  ctap_verify.py ctap2-assert <state.json> # Post-reboot verified GetAssertion + monotonic counter check
"""

import glob
import hashlib
import json
import os
import struct
import sys
import time


def find_dabao_fido_hidraw() -> str:
    for dev in sorted(glob.glob("/sys/class/hidraw/hidraw*")):
        uevent_p = os.path.join(dev, "device", "uevent")
        desc_p = os.path.join(dev, "device", "report_descriptor")
        try:
            uevent = open(uevent_p, "r").read()
            if "1D50:00006197" not in uevent.upper():
                continue
            desc = open(desc_p, "rb").read(3)
            if desc == b"\x06\xd0\xf1":
                return "/dev/" + os.path.basename(dev)
        except OSError:
            continue
    raise RuntimeError("No Dabao FIDO HID device (1d50:6197, Usage Page 0xF1D0) found")


def test_init_ping(dev: str, rounds: int = 3) -> None:
    fd = os.open(dev, os.O_RDWR)
    try:
        def send_pkt(pkt: bytes) -> None:
            assert len(pkt) == 64
            os.write(fd, b"\x00" + pkt)

        def recv_pkt() -> bytes:
            return os.read(fd, 64)

        nonce = b"\x11\x22\x33\x44\x55\x66\x77\x88"
        t0 = time.monotonic()
        init_req = struct.pack(">IBH8s", 0xFFFFFFFF, 0x86, 8, nonce).ljust(64, b"\x00")
        send_pkt(init_req)
        init_resp = recv_pkt()
        dt_init = (time.monotonic() - t0) * 1000.0
        rcid, rcmd, rlen = struct.unpack(">IBH", init_resp[:7])
        assert rcid == 0xFFFFFFFF and rcmd == 0x86 and rlen == 17, f"bad INIT resp: {init_resp[:24].hex()}"
        assert init_resp[7:15] == nonce, "nonce mismatch"
        cid = init_resp[15:19]
        proto = init_resp[19]
        caps = init_resp[23]
        print(f"CTAPHID_INIT OK ({dt_init:.1f} ms): dev={dev} CID={cid.hex()} proto={proto} caps=0x{caps:02x}")

        for i in range(rounds):
            payload = f"dabaoski-dabao-ping-{i}".encode()
            t0 = time.monotonic()
            ping_req = (cid + struct.pack(">BH", 0x81, len(payload)) + payload).ljust(64, b"\x00")
            send_pkt(ping_req)
            ping_resp = recv_pkt()
            dt_ping = (time.monotonic() - t0) * 1000.0
            assert ping_resp[:4] == cid and ping_resp[4] == 0x81, f"bad PING resp: {ping_resp[:24].hex()}"
            plen = struct.unpack(">H", ping_resp[5:7])[0]
            echo = ping_resp[7 : 7 + plen]
            assert echo == payload, f"payload mismatch: {echo!r} != {payload!r}"
            print(f"CTAPHID_PING #{i} OK ({dt_ping:.1f} ms): echoed {echo!r}")
    finally:
        os.close(fd)


def test_ctap2(state_path: str, mode: str) -> None:
    from fido2.hid import CtapHidDevice
    from fido2.ctap2 import Ctap2
    from fido2.cose import CoseKey

    devs = [d for d in CtapHidDevice.list_devices() if d.descriptor.vid == 0x1D50 and d.descriptor.pid == 0x6197]
    if not devs:
        raise RuntimeError("No Dabao CTAP2 HID device found by python-fido2")
    dev = devs[0]
    ctap2 = Ctap2(dev)
    info = ctap2.get_info()
    print(f"GetInfo OK: versions={info.versions} aaguid={info.aaguid.hex()} options={info.options}")
    print(f"  algorithms={info.algorithms} max_msg_size={info.max_msg_size}")

    if mode == "make":
        rp = {"id": "dabaoski.example.test", "name": "Dabaoski HW Verify"}
        creds = {}
        for name, alg in [("ES256", -7), ("ES384", -35)]:
            cdh = hashlib.sha256(f"make-{name}-{time.time()}".encode()).digest()
            user = {"id": f"user-{name}".encode(), "name": f"{name.lower()}@dabaoski.test"}
            t0 = time.monotonic()
            att = ctap2.make_credential(
                cdh,
                rp,
                user,
                [{"type": "public-key", "alg": alg}],
                options={"rk": True},
            )
            dt = (time.monotonic() - t0) * 1000.0
            cred_data = att.auth_data.credential_data
            cred_id = cred_data.credential_id
            pub_cose = dict(cred_data.public_key)
            print(f"MakeCredential {name} (alg={alg}, rk=True) OK in {dt:.1f} ms: cred_id={len(cred_id)}B fmt={att.fmt}")

            cdh_a = hashlib.sha256(f"assert-imm-{name}".encode()).digest()
            t0 = time.monotonic()
            assertion = ctap2.get_assertion(
                rp["id"],
                cdh_a,
                allow_list=[{"type": "public-key", "id": cred_id}],
            )
            dt_a = (time.monotonic() - t0) * 1000.0
            CoseKey.parse(cred_data.public_key).verify(assertion.auth_data + cdh_a, assertion.signature)
            print(
                f"GetAssertion (immediate) {name} OK in {dt_a:.1f} ms: sign_count={assertion.auth_data.counter} sig_verified=True"
            )
            creds[name] = {
                "rp_id": rp["id"],
                "alg": alg,
                "cred_id": cred_id.hex(),
                "pub_cose": {str(k): (v.hex() if isinstance(v, (bytes, bytearray)) else v) for k, v in pub_cose.items()},
                "sign_count": assertion.auth_data.counter,
            }
        with open(state_path, "w") as f:
            json.dump(creds, f, indent=2)
        print(f"Saved {len(creds)} credentials to {state_path}")
    elif mode == "assert":
        creds = json.load(open(state_path))
        for name, entry in creds.items():
            cred_id = bytes.fromhex(entry["cred_id"])
            pub_cose = {}
            for k, v in entry["pub_cose"].items():
                pub_cose[int(k)] = bytes.fromhex(v) if isinstance(v, str) else v
            cdh_a = hashlib.sha256(f"assert-reboot-{name}-{time.time()}".encode()).digest()
            t0 = time.monotonic()
            # State from the original verifier predates the explicit RP ID.
            assertion = ctap2.get_assertion(
                entry.get("rp_id", "le-baoski.example.test"),
                cdh_a,
                allow_list=[{"type": "public-key", "id": cred_id}],
            )
            dt_a = (time.monotonic() - t0) * 1000.0
            CoseKey.parse(pub_cose).verify(assertion.auth_data + cdh_a, assertion.signature)
            print(
                f"GetAssertion (POST-REBOOT) {name} OK in {dt_a:.1f} ms: sign_count={assertion.auth_data.counter} (prev={entry['sign_count']}) sig_verified=True"
            )
            assert assertion.auth_data.counter >= entry["sign_count"], "sign counter regressed!"


def main() -> None:
    mode = sys.argv[1] if len(sys.argv) > 1 else "ping"
    if mode == "ping":
        dev = find_dabao_fido_hidraw()
        test_init_ping(dev)
    elif mode == "ctap2-make":
        test_ctap2(sys.argv[2], "make")
    elif mode == "ctap2-assert":
        test_ctap2(sys.argv[2], "assert")
    else:
        raise SystemExit(f"unknown mode: {mode}")


if __name__ == "__main__":
    main()
