use core::fmt;

use crate::WireError;

/// Stack-backed `core::fmt::Write` adapter with zero heap allocations.
pub(crate) struct BufWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
    overflowed: bool,
}

impl<'a> BufWriter<'a> {
    pub(crate) fn new(buf: &'a mut [u8]) -> Self {
        Self {
            buf,
            pos: 0,
            overflowed: false,
        }
    }

    pub(crate) fn finish(self) -> Result<usize, WireError> {
        if self.overflowed {
            Err(WireError::BufferTooSmall)
        } else {
            Ok(self.pos)
        }
    }
}

impl fmt::Write for BufWriter<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let Some(end) = self.pos.checked_add(bytes.len()) else {
            self.overflowed = true;
            return Err(fmt::Error);
        };
        if end > self.buf.len() {
            self.overflowed = true;
            return Err(fmt::Error);
        }
        self.buf[self.pos..end].copy_from_slice(bytes);
        self.pos = end;
        Ok(())
    }
}
