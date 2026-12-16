#!/usr/bin/env python3
"""Zero-extra-dep serial UF2 flasher, console helper, and verifier for Dabaoski on Baochip Dabao.

Requires only Python 3 + pyserial (`sudo apt install python3-serial`).
Flashes UF2 images over `boot1`'s USB CDC-ACM `uf2 <base64>` protocol (~700-900 blk/s)
without needing mass-storage mounting or sudo, and verifies every 256 B block ACK.
"""

import base64
import os
import re
import struct
import subprocess
import sys
import time
import serial

DEFAULT_PORT = "/dev/ttyACM0"
BAUD = 1_000_000
WROTE_RE = re.compile(r"Wrote\s+(\d+)\s+to\s+0x([0-9a-fA-F]+)")


def open_serial(port: str = DEFAULT_PORT, timeout: float = 0.2) -> serial.Serial:
    return serial.Serial(port, BAUD, timeout=timeout)


def drain(ser: serial.Serial, wait_s: float = 0.3) -> str:
    end = time.time() + wait_s
    buf = bytearray()
    while time.time() < end:
        n = ser.in_waiting
        if n:
            buf.extend(ser.read(n))
        else:
            time.sleep(0.01)
    return buf.decode("utf-8", errors="replace")


def wait_for_usb(vid_pid: str, timeout: float = 12.0) -> None:
    t0 = time.time()
    while time.time() - t0 < timeout:
        out = subprocess.run(["lsusb", "-d", vid_pid], capture_output=True, text=True).stdout
        if vid_pid in out:
            return
        time.sleep(0.1)
    raise RuntimeError(f"Timed out waiting for USB device {vid_pid}")


def wait_for_port(port: str = DEFAULT_PORT, timeout: float = 12.0) -> None:
    t0 = time.time()
    while not os.path.exists(port) and time.time() - t0 < timeout:
        time.sleep(0.05)
    if not os.path.exists(port):
        raise RuntimeError(f"Timed out waiting for {port}")
    time.sleep(0.3)


def verify_uf2_inif_offsets(path: str) -> None:
    """Verify every IniF tag in a detached apps.uf2 points to non-zero bytes in RRAM."""
    data = open(path, "rb").read()
    assert len(data) % 512 == 0, f"{path}: size {len(data)} not a multiple of 512"
    raw = bytearray()
    base_addr = None
    for i in range(0, len(data), 512):
        addr, plen = struct.unpack("<II", data[i + 12 : i + 20])
        if base_addr is None:
            base_addr = addr
        raw.extend(data[i + 32 : i + 32 + plen])
    if base_addr != 0x602FFD00:
        return  # Only check detached apps.uf2 at APP_RRAM_START
    off = 768
    if raw[off : off + 4] != b"XArg":
        raise RuntimeError(f"{path}: missing XArg header at offset 0x300")
    end_total = off + struct.unpack("<I", raw[off + 8 : off + 12])[0] * 4
    pos = off
    idx = 0
    while pos < end_total:
        name = bytes(raw[pos : pos + 4])
        _crc, sz = struct.unpack("<HH", raw[pos + 4 : pos + 8])
        words = struct.unpack(f"<{sz}I", raw[pos + 8 : pos + 8 + sz * 4])
        if name == b"IniF":
            phys = 0x600A0000 + words[0]
            raw_off = phys - 0x602FFD00
            if raw_off < 0 or raw_off + 8 > len(raw) or raw[raw_off : raw_off + 8] == bytes(8):
                raise RuntimeError(
                    f"{path}: IniF[{idx}] load_offset=0x{words[0]:08x} -> phys 0x{phys:08x} "
                    "points to zero/OOB bytes (likely xous-app-uf2 -0x1000 multi-ELF bug!)"
                )
        pos += 8 + sz * 4
        idx += 1


def flash_uf2(port: str, path: str) -> None:
    usb_out = subprocess.run(["lsusb", "-d", "1d50:6196"], capture_output=True, text=True).stdout
    if "1d50:6196" not in usb_out:
        raise RuntimeError("Dabao is NOT in boot1 mode (1d50:6196); refusing to flash!")
    verify_uf2_inif_offsets(path)
    data = open(path, "rb").read()
    assert len(data) % 512 == 0, f"{path}: size {len(data)} not a multiple of 512"
    nblocks = len(data) // 512
    print(f"[flash] {path}: {len(data)} bytes ({nblocks} UF2 blocks)")

    with open_serial(port, timeout=0.05) as ser:
        drain(ser, 0.2)
        ser.write(b"localecho off\r\n")
        drain(ser, 0.1)

        t0 = time.time()
        min_addr, max_addr = None, None
        for idx in range(nblocks):
            blk = data[idx * 512 : (idx + 1) * 512]
            magic0, _magic1, _flags, addr, plen = struct.unpack("<IIIII", blk[:20])
            magic_end = struct.unpack("<I", blk[508:512])[0]
            assert magic0 == 0x0A324655 and magic_end == 0x0AB16F30, f"bad UF2 magic at block {idx}"
            min_addr = addr if min_addr is None else min(min_addr, addr)
            max_addr = addr + plen if max_addr is None else max(max_addr, addr + plen)

            b64 = base64.b64encode(blk).decode("ascii")
            cmd = f"uf2 {b64}\r\n".encode("ascii")

            ok = False
            last_resp = ""
            for _attempt in range(4):
                ser.reset_input_buffer()
                ser.write(cmd)
                ser.flush()
                deadline = time.time() + 1.5
                buf = bytearray()
                while time.time() < deadline:
                    chunk = ser.read(ser.in_waiting or 1)
                    if chunk:
                        buf.extend(chunk)
                        txt = buf.decode("utf-8", errors="ignore")
                        m = WROTE_RE.search(txt)
                        if m and int(m.group(1)) == plen and int(m.group(2), 16) == addr:
                            ok = True
                            break
                        if any(
                            e in txt
                            for e in ("Invalid write address", "Write error", "Decode error", "invalid u2f")
                        ):
                            last_resp = txt.strip()
                            break
                if ok:
                    break
                last_resp = buf.decode("utf-8", errors="ignore").strip()
                time.sleep(0.05)

            if not ok:
                raise RuntimeError(f"block {idx}/{nblocks} @ 0x{addr:08x} failed: {last_resp!r}")

            if (idx + 1) % 250 == 0 or idx + 1 == nblocks:
                dt = time.time() - t0
                rate = (idx + 1) / max(dt, 1e-3)
                print(f"  {idx + 1}/{nblocks} blocks ({100.0 * (idx + 1) / nblocks:.1f}%, {rate:.0f} blk/s, {dt:.1f}s)")

        print(f"[flash] DONE {path}: range 0x{min_addr:08x}..0x{max_addr:08x} in {time.time() - t0:.1f}s")


def run_cmd(port: str, cmd: str, wait_s: float = 2.0) -> None:
    with open_serial(port, timeout=0.1) as ser:
        ser.dtr = True
        drain(ser, 0.15)
        ser.write((cmd + "\r\n").encode("utf-8"))
        ser.flush()
        try:
            print(drain(ser, wait_s), end="")
        except (serial.SerialException, OSError):
            pass  # Expected if command reboots/re-enumerates USB


def xous_ctl(port: str, cmd: str) -> None:
    """Send a command (`status` or `reboot`) to `dabaoski-ctap-svc` built with `hw-serial-ctl`."""
    wait_for_port(port)
    with open_serial(port, timeout=0.4) as ser:
        ser.dtr = True
        ser.write(b"\n")
        ser.flush()
        time.sleep(0.15)
        ser.read(4096)
        ser.write((cmd + "\n").encode("utf-8"))
        ser.flush()
        if cmd == "reboot":
            wait_for_usb("1d50:6196")
            print("[ctl] Dabao rebooted to boot1 (1d50:6196)")
        else:
            time.sleep(0.5)
            print(ser.read(8192).decode("utf-8", errors="replace"), end="")


def main() -> None:
    if len(sys.argv) < 2:
        print(
            "usage:\n"
            "  dabao_flash.py flash <uf2...>        # Flash UF2 file(s) in boot1 (1d50:6196)\n"
            "  dabao_flash.py cmd <boot1_cmd> [s]   # Send boot1 REPL command (audit, boot, reset)\n"
            "  dabao_flash.py verify <apps.uf2>     # Check multi-ELF IniF alignment offline\n"
            "  dabao_flash.py status                # Query hw-serial-ctl status in Xous (1d50:6197)\n"
            "  dabao_flash.py reboot                # Software-reboot hw-serial-ctl Xous -> boot1"
        )
        sys.exit(2)
    action = sys.argv[1]
    port = os.environ.get("DABAO_PORT", DEFAULT_PORT)
    if action == "flash":
        for p in sys.argv[2:]:
            flash_uf2(port, p)
    elif action == "cmd":
        run_cmd(port, sys.argv[2], float(sys.argv[3]) if len(sys.argv) > 3 else 2.0)
    elif action == "verify":
        for p in sys.argv[2:]:
            verify_uf2_inif_offsets(p)
            print(f"[verify] OK: {p}")
    elif action in ("status", "reboot"):
        xous_ctl(port, action)
    else:
        raise SystemExit(f"unknown action: {action}")


if __name__ == "__main__":
    main()
