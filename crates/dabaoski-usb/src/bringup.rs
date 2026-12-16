//! Minimal CTAPHID `INIT` and `PING` bring-up responder.
//!
//! Generalized from `apps-dabao/dabao-console/src/ctap.rs` into a pure,
//! host-testable responder for Milestone 1 USB validation before full OpenSK
//! integration is wired up.

use crate::{HID_PACKET_SIZE, HidPacket};

/// Broadcast channel ID used for `CTAPHID_INIT`.
pub const BROADCAST_CID: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];

/// CTAPHID command bytes (with bit 7 `TYPE_INIT = 0x80` set).
pub const CMD_PING: u8 = 0x81;
pub const CMD_INIT: u8 = 0x86;
pub const CMD_ERROR: u8 = 0xBF;

/// CTAPHID protocol version (always 2).
pub const CTAPHID_PROTOCOL_VERSION: u8 = 2;

/// Capability bitflags advertised in `CTAPHID_INIT` responses.
pub const CAPABILITY_WINK: u8 = 0x01;
pub const CAPABILITY_CBOR: u8 = 0x04;
pub const CAPABILITY_NMSG: u8 = 0x08;

/// Stateless/lightweight CTAPHID bring-up responder for smoke-testing Dabao USB HID.
#[derive(Debug)]
pub struct BringupResponder {
    next_cid: u32,
}

impl Default for BringupResponder {
    fn default() -> Self {
        Self::new()
    }
}

impl BringupResponder {
    pub const fn new() -> Self {
        // Start at a recognizable non-zero, non-broadcast CID.
        Self { next_cid: 0x1234_5678 }
    }

    /// Process one incoming 64-byte CTAPHID packet and return an optional response packet.
    ///
    /// Supports:
    /// - `CTAPHID_INIT` (`0x86`) on broadcast CID `0xFFFFFFFF`
    /// - Single-packet `CTAPHID_PING` (`0x81`) echoing up to 57 bytes of payload
    pub fn process_packet(&mut self, incoming: &HidPacket) -> Option<HidPacket> {
        let cid = &incoming[0..4];
        let cmd = incoming[4];
        let bcnt = u16::from_be_bytes([incoming[5], incoming[6]]) as usize;

        match cmd {
            CMD_INIT if cid == BROADCAST_CID && bcnt == 8 => {
                let allocated_cid = self.alloc_cid();
                let mut resp = [0u8; HID_PACKET_SIZE];
                // Echo broadcast CID, command, and 17-byte (0x0011) response length.
                resp[0..4].copy_from_slice(&BROADCAST_CID);
                resp[4] = CMD_INIT;
                resp[5..7].copy_from_slice(&17u16.to_be_bytes());
                // Echo 8-byte host nonce.
                resp[7..15].copy_from_slice(&incoming[7..15]);
                // Allocated 4-byte channel ID.
                resp[15..19].copy_from_slice(&allocated_cid.to_be_bytes());
                // CTAPHID protocol version (2), device version (0.1.0), capabilities (WINK | CBOR).
                resp[19] = CTAPHID_PROTOCOL_VERSION;
                resp[20] = 0; // major
                resp[21] = 1; // minor
                resp[22] = 0; // build
                resp[23] = CAPABILITY_WINK | CAPABILITY_CBOR;
                Some(resp)
            }
            CMD_PING if bcnt <= HID_PACKET_SIZE - 7 => {
                let mut resp = [0u8; HID_PACKET_SIZE];
                resp[0..7].copy_from_slice(&incoming[0..7]);
                resp[7..7 + bcnt].copy_from_slice(&incoming[7..7 + bcnt]);
                Some(resp)
            }
            _ => None,
        }
    }

    fn alloc_cid(&mut self) -> u32 {
        let cid = self.next_cid;
        self.next_cid = self.next_cid.wrapping_add(1);
        if self.next_cid == 0 || self.next_cid == u32::MAX {
            self.next_cid = 1;
        }
        cid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_init_and_ping() {
        let mut responder = BringupResponder::new();

        // Construct CTAPHID_INIT with 8-byte nonce.
        let mut init_pkt = [0u8; HID_PACKET_SIZE];
        init_pkt[0..4].copy_from_slice(&BROADCAST_CID);
        init_pkt[4] = CMD_INIT;
        init_pkt[5..7].copy_from_slice(&8u16.to_be_bytes());
        let nonce = [0x01, 0x02, 0x03, 0x04, 0xAA, 0xBB, 0xCC, 0xDD];
        init_pkt[7..15].copy_from_slice(&nonce);

        let resp = responder.process_packet(&init_pkt).expect("INIT response");
        assert_eq!(&resp[0..4], &BROADCAST_CID);
        assert_eq!(resp[4], CMD_INIT);
        assert_eq!(u16::from_be_bytes([resp[5], resp[6]]), 17);
        assert_eq!(&resp[7..15], &nonce);
        let assigned_cid = &resp[15..19];
        assert_eq!(assigned_cid, &0x1234_5678u32.to_be_bytes());
        assert_eq!(resp[19], CTAPHID_PROTOCOL_VERSION);
        assert_eq!(resp[23], CAPABILITY_WINK | CAPABILITY_CBOR);

        // Construct CTAPHID_PING on the assigned CID.
        let mut ping_pkt = [0u8; HID_PACKET_SIZE];
        ping_pkt[0..4].copy_from_slice(assigned_cid);
        ping_pkt[4] = CMD_PING;
        let payload = b"dabaoski-ping";
        ping_pkt[5..7].copy_from_slice(&(payload.len() as u16).to_be_bytes());
        ping_pkt[7..7 + payload.len()].copy_from_slice(payload);

        let ping_resp = responder.process_packet(&ping_pkt).expect("PING response");
        assert_eq!(&ping_resp[0..4], assigned_cid);
        assert_eq!(ping_resp[4], CMD_PING);
        assert_eq!(&ping_resp[7..7 + payload.len()], payload);
    }
}
