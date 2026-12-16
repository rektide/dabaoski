//! Minimal, zero-dependency BER-TLV encoder and decoder for NIST SP 800-73 PIV.
//!
//! Supports 1-to-4-byte BER-TLV tags (e.g. `0x7C`, `0x7F49`, `0x5FC105`) and
//! definite lengths up to `65_535` bytes (`<0x80`, `0x81`, `0x82`).

use alloc::vec::Vec;

/// Errors returned while decoding BER-TLV input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TlvError {
    Truncated,
    InvalidTag,
    InvalidLength,
}

/// Borrowed BER-TLV object `(tag, value)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tlv<'a> {
    pub tag: u32,
    pub value: &'a [u8],
}

/// Parse one BER-TLV tag from the beginning of `input`, returning `(tag, bytes_consumed)`.
pub fn parse_tag(input: &[u8]) -> Result<(u32, usize), TlvError> {
    if input.is_empty() {
        return Err(TlvError::Truncated);
    }
    let first = input[0];
    if (first & 0x1F) != 0x1F {
        return Ok((first as u32, 1));
    }

    let mut tag = first as u32;
    let mut idx = 1;
    loop {
        if idx >= input.len() {
            return Err(TlvError::Truncated);
        }
        if idx >= 4 {
            return Err(TlvError::InvalidTag);
        }
        let b = input[idx];
        tag = (tag << 8) | (b as u32);
        idx += 1;
        if (b & 0x80) == 0 {
            break;
        }
    }
    Ok((tag, idx))
}

/// Parse one definite BER-TLV length from `input`, returning `(len, bytes_consumed)`.
pub fn parse_length(input: &[u8]) -> Result<(usize, usize), TlvError> {
    if input.is_empty() {
        return Err(TlvError::Truncated);
    }
    let first = input[0];
    if first < 0x80 {
        Ok((first as usize, 1))
    } else if first == 0x81 {
        if input.len() < 2 {
            return Err(TlvError::Truncated);
        }
        Ok((input[1] as usize, 2))
    } else if first == 0x82 {
        if input.len() < 3 {
            return Err(TlvError::Truncated);
        }
        let len = u16::from_be_bytes([input[1], input[2]]) as usize;
        Ok((len, 3))
    } else {
        // Reject indefinite length (0x80) and > 65535-byte lengths (0x83+).
        Err(TlvError::InvalidLength)
    }
}

/// Parse the next BER-TLV element from `input`, returning `(tlv, rest)`.
pub fn parse_one(input: &[u8]) -> Result<(Tlv<'_>, &[u8]), TlvError> {
    let (tag, tag_len) = parse_tag(input)?;
    let (val_len, len_len) = parse_length(&input[tag_len..])?;
    let val_start = tag_len + len_len;
    let val_end = val_start.checked_add(val_len).ok_or(TlvError::InvalidLength)?;
    if val_end > input.len() {
        return Err(TlvError::Truncated);
    }
    Ok((
        Tlv {
            tag,
            value: &input[val_start..val_end],
        },
        &input[val_end..],
    ))
}

/// Parse a `tag` encoded as big-endian bytes (as carried inside PIV `5C <tag>`).
pub fn tag_from_bytes(bytes: &[u8]) -> Result<u32, TlvError> {
    if bytes.is_empty() || bytes.len() > 4 {
        return Err(TlvError::InvalidTag);
    }
    let mut tag = 0u32;
    for &b in bytes {
        tag = (tag << 8) | (b as u32);
    }
    Ok(tag)
}

/// Zero-copy iterator over concatenated BER-TLV elements.
#[derive(Clone, Debug)]
pub struct TlvIter<'a> {
    rest: &'a [u8],
}

impl<'a> TlvIter<'a> {
    pub const fn new(input: &'a [u8]) -> Self {
        Self { rest: input }
    }
}

impl<'a> Iterator for TlvIter<'a> {
    type Item = Result<Tlv<'a>, TlvError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.rest.is_empty() {
            return None;
        }
        match parse_one(self.rest) {
            Ok((tlv, next_rest)) => {
                self.rest = next_rest;
                Some(Ok(tlv))
            }
            Err(err) => {
                self.rest = &[];
                Some(Err(err))
            }
        }
    }
}

/// Find the first element with matching `tag` in a sequence of sibling BER-TLVs.
pub fn find_tag(input: &[u8], tag: u32) -> Result<Option<&[u8]>, TlvError> {
    for item in TlvIter::new(input) {
        let tlv = item?;
        if tlv.tag == tag {
            return Ok(Some(tlv.value));
        }
    }
    Ok(None)
}

/// Append a big-endian BER-TLV tag (`1..=4` bytes, skipping leading zero bytes).
pub fn push_tag(out: &mut Vec<u8>, tag: u32) {
    let bytes = tag.to_be_bytes();
    let start = bytes.iter().position(|&b| b != 0).unwrap_or(3);
    out.extend_from_slice(&bytes[start..]);
}

/// Append a definite BER-TLV length (`0..=65_535` bytes).
pub fn push_length(out: &mut Vec<u8>, len: usize) {
    if len < 0x80 {
        out.push(len as u8);
    } else if len <= 0xFF {
        out.push(0x81);
        out.push(len as u8);
    } else {
        debug_assert!(len <= 0xFFFF);
        out.push(0x82);
        out.extend_from_slice(&(len as u16).to_be_bytes());
    }
}

/// Append a complete BER-TLV (`tag || length || value`).
pub fn push_tlv(out: &mut Vec<u8>, tag: u32, value: &[u8]) {
    push_tag(out, tag);
    push_length(out, value.len());
    out.extend_from_slice(value);
}

/// Encode a single BER-TLV into a fresh `Vec<u8>`.
pub fn encode_tlv(tag: u32, value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len() + 8);
    push_tlv(&mut out, tag, value);
    out
}
