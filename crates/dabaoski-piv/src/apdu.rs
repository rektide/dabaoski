//! ISO 7816-4 Command/Response APDU parsing, serialization, command chaining,
//! and `GET RESPONSE` (`0xC0`) response chaining.

use alloc::vec::Vec;

/// Maximum accumulated payload accepted across chained command APDUs (`CLA & 0x10 != 0`).
///
/// Sized for 3 KiB+ X.509 certificates wrapped in BER-TLV `5C ... 53 ...`.
pub const MAX_CHAINED_COMMAND_LEN: usize = 4096;

/// ISO 7816-4 Status Words.
pub const SW_OK: u16 = 0x9000;
/// `61 XX` — more response bytes available (`XX == 0x00` means `>= 256` bytes remain).
pub const SW_BYTES_REMAINING: u16 = 0x6100;
/// `63 CX` — verification failed; low nibble `X` encodes remaining retries (`0..=15`).
pub const SW_VERIFY_FAIL: u16 = 0x63C0;
pub const SW_WRONG_LENGTH: u16 = 0x6700;
pub const SW_SECURITY_STATUS: u16 = 0x6982;
pub const SW_AUTH_BLOCKED: u16 = 0x6983;
pub const SW_CONDITIONS_NOT_SATISFIED: u16 = 0x6985;
pub const SW_WRONG_DATA: u16 = 0x6A80;
pub const SW_FUNC_NOT_SUPPORTED: u16 = 0x6A81;
pub const SW_FILE_NOT_FOUND: u16 = 0x6A82;
pub const SW_INCORRECT_P1P2: u16 = 0x6A86;
pub const SW_REF_DATA_NOT_FOUND: u16 = 0x6A88;
pub const SW_INS_NOT_SUPPORTED: u16 = 0x6D00;
pub const SW_CLA_NOT_SUPPORTED: u16 = 0x6E00;
pub const SW_INTERNAL_ERROR: u16 = 0x6F00;

/// Format `SW_VERIFY_FAIL | (retries & 0x0F)`.
#[inline]
pub const fn sw_verify_fail(retries_remaining: u8) -> u16 {
    SW_VERIFY_FAIL | ((retries_remaining & 0x0F) as u16)
}

/// Format ISO 7816-4 `61 XX` status word for `remaining` unread response bytes.
///
/// Per ISO 7816-4 §5.1.3, `SW2 = 0x00` signals `>= 256` bytes remaining (prompting
/// OpenSC / `pcsc-lite` to issue `GET RESPONSE` with `Le = 0x00` = 256 bytes);
/// `1..=255` encodes the exact remaining count.
#[inline]
pub const fn sw_bytes_remaining(remaining: usize) -> u16 {
    let sw2 = if remaining >= 256 {
        0x00u16
    } else {
        remaining as u16
    };
    SW_BYTES_REMAINING | sw2
}

/// Parsed ISO 7816-4 Command APDU (supports Cases 1, 2S, 2E, 3S, 3E, 4S, 4E).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandApdu {
    pub cla: u8,
    pub ins: u8,
    pub p1: u8,
    pub p2: u8,
    pub data: Vec<u8>,
    pub le: Option<usize>,
}

impl CommandApdu {
    /// Parse raw ISO 7816-4 Command APDU bytes.
    pub fn parse(raw: &[u8]) -> Result<Self, u16> {
        if raw.len() < 4 {
            return Err(SW_WRONG_LENGTH);
        }
        let cla = raw[0];
        let ins = raw[1];
        let p1 = raw[2];
        let p2 = raw[3];
        let body = &raw[4..];

        match body.len() {
            // Case 1: header only
            0 => Ok(Self {
                cla,
                ins,
                p1,
                p2,
                data: Vec::new(),
                le: None,
            }),
            // Case 2S: 1-byte Le
            1 => {
                let le = if body[0] == 0 { 256 } else { body[0] as usize };
                Ok(Self {
                    cla,
                    ins,
                    p1,
                    p2,
                    data: Vec::new(),
                    le: Some(le),
                })
            }
            _ => {
                if body[0] != 0 {
                    // Short Lc (Case 3S or 4S)
                    let lc = body[0] as usize;
                    if body.len() == 1 + lc {
                        Ok(Self {
                            cla,
                            ins,
                            p1,
                            p2,
                            data: body[1..1 + lc].to_vec(),
                            le: None,
                        })
                    } else if body.len() == 2 + lc {
                        let le_byte = body[1 + lc];
                        let le = if le_byte == 0 { 256 } else { le_byte as usize };
                        Ok(Self {
                            cla,
                            ins,
                            p1,
                            p2,
                            data: body[1..1 + lc].to_vec(),
                            le: Some(le),
                        })
                    } else {
                        Err(SW_WRONG_LENGTH)
                    }
                } else {
                    // Extended framing (`body[0] == 0x00`)
                    if body.len() == 3 {
                        // Case 2E: `00 Le1 Le2`
                        let le_raw = u16::from_be_bytes([body[1], body[2]]) as usize;
                        let le = if le_raw == 0 { 65_536 } else { le_raw };
                        Ok(Self {
                            cla,
                            ins,
                            p1,
                            p2,
                            data: Vec::new(),
                            le: Some(le),
                        })
                    } else if body.len() > 3 {
                        let lc = u16::from_be_bytes([body[1], body[2]]) as usize;
                        if lc == 0 {
                            return Err(SW_WRONG_LENGTH);
                        }
                        if body.len() == 3 + lc {
                            // Case 3E: `00 Lc1 Lc2 Data`
                            Ok(Self {
                                cla,
                                ins,
                                p1,
                                p2,
                                data: body[3..3 + lc].to_vec(),
                                le: None,
                            })
                        } else if body.len() == 5 + lc {
                            // Case 4E: `00 Lc1 Lc2 Data Le1 Le2`
                            let le_raw =
                                u16::from_be_bytes([body[3 + lc], body[4 + lc]]) as usize;
                            let le = if le_raw == 0 { 65_536 } else { le_raw };
                            Ok(Self {
                                cla,
                                ins,
                                p1,
                                p2,
                                data: body[3..3 + lc].to_vec(),
                                le: Some(le),
                            })
                        } else {
                            Err(SW_WRONG_LENGTH)
                        }
                    } else {
                        Err(SW_WRONG_LENGTH)
                    }
                }
            }
        }
    }

    /// Returns `true` when ISO 7816-4 command chaining bit (`CLA & 0x10`) is set.
    #[inline]
    pub const fn is_chained(&self) -> bool {
        (self.cla & 0x10) != 0
    }

    /// Encode this command APDU into raw bytes (useful for host tests & bridges).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(9 + self.data.len());
        out.push(self.cla);
        out.push(self.ins);
        out.push(self.p1);
        out.push(self.p2);

        let needs_ext = self.data.len() > 255 || self.le.is_some_and(|le| le > 256);
        if self.data.is_empty() {
            if let Some(le) = self.le {
                if needs_ext {
                    out.push(0x00);
                    let encoded = if le >= 65_536 { 0u16 } else { le as u16 };
                    out.extend_from_slice(&encoded.to_be_bytes());
                } else {
                    out.push(if le == 256 { 0x00 } else { le as u8 });
                }
            }
        } else if needs_ext {
            out.push(0x00);
            out.extend_from_slice(&(self.data.len() as u16).to_be_bytes());
            out.extend_from_slice(&self.data);
            if let Some(le) = self.le {
                let encoded = if le >= 65_536 { 0u16 } else { le as u16 };
                out.extend_from_slice(&encoded.to_be_bytes());
            }
        } else {
            out.push(self.data.len() as u8);
            out.extend_from_slice(&self.data);
            if let Some(le) = self.le {
                out.push(if le == 256 { 0x00 } else { le as u8 });
            }
        }
        out
    }
}

/// ISO 7816-4 Response APDU (`data || SW1 || SW2`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApduResponse {
    pub data: Vec<u8>,
    pub sw: u16,
}

impl ApduResponse {
    #[inline]
    pub const fn status(sw: u16) -> Self {
        Self {
            data: Vec::new(),
            sw,
        }
    }

    #[inline]
    pub const fn ok_empty() -> Self {
        Self::status(SW_OK)
    }

    #[inline]
    pub fn ok(data: Vec<u8>) -> Self {
        Self { data, sw: SW_OK }
    }

    #[inline]
    pub fn with_sw(data: Vec<u8>, sw: u16) -> Self {
        Self { data, sw }
    }

    /// Serialize to wire bytes (`data || SW1 || SW2`).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.data.len() + 2);
        out.extend_from_slice(&self.data);
        out.extend_from_slice(&self.sw.to_be_bytes());
        out
    }
}

/// Reassembles incoming chained command APDUs (`CLA & 0x10 != 0`).
#[derive(Clone, Debug, Default)]
pub struct CommandChainer {
    header: Option<(u8, u8, u8)>, // (ins, p1, p2)
    buffer: Vec<u8>,
}

/// Outcome of feeding a parsed [`CommandApdu`] into [`CommandChainer`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChainStep {
    /// Intermediate chained frame buffered; respond immediately with `90 00`.
    MoreExpected,
    /// Complete command ready for applet dispatch.
    Complete(CommandApdu),
}

impl CommandChainer {
    pub const fn new() -> Self {
        Self {
            header: None,
            buffer: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.header = None;
        self.buffer.clear();
    }

    /// Feed a single command APDU into the chainer.
    pub fn push(&mut self, mut cmd: CommandApdu) -> Result<ChainStep, u16> {
        // Validate standard ISO 7816-4 PIV CLA byte (basic logical channel 0, optional chaining bit 0x10).
        if (cmd.cla & 0xEF) != 0x00 {
            self.clear();
            return Err(SW_CLA_NOT_SUPPORTED);
        }

        let key = (cmd.ins, cmd.p1, cmd.p2);
        if cmd.is_chained() {
            match self.header {
                None => {
                    if cmd.data.len() > MAX_CHAINED_COMMAND_LEN {
                        return Err(SW_WRONG_LENGTH);
                    }
                    self.header = Some(key);
                    self.buffer.clear();
                    self.buffer.extend_from_slice(&cmd.data);
                }
                Some(prev) if prev == key => {
                    if self.buffer.len().saturating_add(cmd.data.len()) > MAX_CHAINED_COMMAND_LEN {
                        self.clear();
                        return Err(SW_WRONG_LENGTH);
                    }
                    self.buffer.extend_from_slice(&cmd.data);
                }
                Some(_) => {
                    self.clear();
                    return Err(SW_CONDITIONS_NOT_SATISFIED);
                }
            }
            Ok(ChainStep::MoreExpected)
        } else if let Some(prev) = self.header.take() {
            if prev != key {
                self.buffer.clear();
                return Err(SW_CONDITIONS_NOT_SATISFIED);
            }
            if self.buffer.len().saturating_add(cmd.data.len()) > MAX_CHAINED_COMMAND_LEN {
                self.buffer.clear();
                return Err(SW_WRONG_LENGTH);
            }
            let mut combined = core::mem::take(&mut self.buffer);
            combined.extend_from_slice(&cmd.data);
            cmd.data = combined;
            Ok(ChainStep::Complete(cmd))
        } else {
            Ok(ChainStep::Complete(cmd))
        }
    }
}

/// Paginates large responses across `GET RESPONSE` (`0xC0`) APDUs with `61 XX` SWs.
#[derive(Clone, Debug, Default)]
pub struct ResponseChainer {
    remaining: Vec<u8>,
    offset: usize,
}

impl ResponseChainer {
    /// Default short-APDU chunk ceiling when the caller omits `Le`.
    pub const DEFAULT_CHUNK_LEN: usize = 255;

    pub const fn new() -> Self {
        Self {
            remaining: Vec::new(),
            offset: 0,
        }
    }

    pub fn clear(&mut self) {
        self.remaining.clear();
        self.offset = 0;
    }

    pub fn has_pending(&self) -> bool {
        self.offset < self.remaining.len()
    }

    /// Stage a full response payload and return the first APDU chunk honoring `le`.
    pub fn start(&mut self, full: Vec<u8>, le: Option<usize>) -> ApduResponse {
        self.clear();
        let max_len = match le {
            Some(0) | None => Self::DEFAULT_CHUNK_LEN,
            Some(n) => n,
        };
        if full.len() <= max_len {
            return ApduResponse::ok(full);
        }
        let first = full[..max_len].to_vec();
        let left = full.len() - max_len;
        self.remaining = full;
        self.offset = max_len;
        ApduResponse::with_sw(first, sw_bytes_remaining(left))
    }

    /// Serve the next chunk in response to `GET RESPONSE` (`INS = 0xC0`).
    pub fn next_chunk(&mut self, le: Option<usize>) -> ApduResponse {
        if !self.has_pending() {
            return ApduResponse::status(SW_CONDITIONS_NOT_SATISFIED);
        }
        let avail = self.remaining.len() - self.offset;
        let req = match le {
            Some(0) | None => Self::DEFAULT_CHUNK_LEN,
            Some(n) => n,
        };
        let take = avail.min(req);
        let chunk = self.remaining[self.offset..self.offset + take].to_vec();
        self.offset += take;
        let left = self.remaining.len() - self.offset;
        if left == 0 {
            self.clear();
            ApduResponse::ok(chunk)
        } else {
            ApduResponse::with_sw(chunk, sw_bytes_remaining(left))
        }
    }
}
