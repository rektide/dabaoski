//! In-memory [`opensk::api::persist::Persist`] backend for host testing and bring-up.
//!
//! On Dabao hardware, this is replaced by the RRAM/wasefire-store `Persist`
//! implementation from `dabaoski-store` / `dabaoski-store-svc`.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use opensk::api::persist::{Persist, PersistIter, keys};
use opensk::ctap::status_code::{Ctap2StatusCode, CtapResult};

/// Maximum key index supported by OpenSK's `Persist` key-value contract (`0..=4095`).
pub const MAX_PERSIST_KEY: usize = 4095;

/// Maximum value length in bytes supported by OpenSK's `Persist` key-value contract.
pub const MAX_PERSIST_VALUE_LEN: usize = 1023;

/// Deterministic in-memory key-value store implementing [`opensk::api::persist::Persist`].
///
/// Enforces OpenSK's documented key (`0..=4095`) and value (`<= 1023` bytes) bounds
/// and exposes storage telemetry helpers for host tests and RRAM budget analysis.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemPersist {
    entries: BTreeMap<usize, Vec<u8>>,
}

impl MemPersist {
    /// Create an empty in-memory persistence store.
    pub const fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    /// Number of stored key-value entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the store has no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Read-only view of all raw key-value entries.
    pub fn entries(&self) -> &BTreeMap<usize, Vec<u8>> {
        &self.entries
    }

    /// Total payload bytes currently stored across all keys (excluding store framing overhead).
    pub fn total_value_bytes(&self) -> usize {
        self.entries.values().map(Vec::len).sum()
    }

    /// Iterate over stored resident credential entries (`keys::CREDENTIALS`).
    pub fn credential_entries(&self) -> impl Iterator<Item = (usize, &[u8])> {
        self.entries
            .iter()
            .filter(|(k, _)| keys::CREDENTIALS.contains(*k))
            .map(|(k, v)| (*k, v.as_slice()))
    }

    /// Number of stored resident credentials.
    pub fn credential_count(&self) -> usize {
        self.credential_entries().count()
    }
}

impl Persist for MemPersist {
    fn find(&self, key: usize) -> CtapResult<Option<Vec<u8>>> {
        Ok(self.entries.get(&key).cloned())
    }

    fn insert(&mut self, key: usize, value: &[u8]) -> CtapResult<()> {
        if key > MAX_PERSIST_KEY || value.len() > MAX_PERSIST_VALUE_LEN {
            return Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR);
        }
        self.entries.insert(key, value.to_vec());
        Ok(())
    }

    fn remove(&mut self, key: usize) -> CtapResult<()> {
        self.entries.remove(&key);
        Ok(())
    }

    fn iter(&self) -> CtapResult<PersistIter<'_>> {
        Ok(Box::new(self.entries.keys().copied().map(Ok)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mem_persist_crud_and_bounds() {
        let mut store = MemPersist::new();
        assert!(store.is_empty());

        store.insert(42, b"hello").unwrap();
        assert_eq!(store.find(42).unwrap(), Some(b"hello".to_vec()));
        assert_eq!(store.len(), 1);
        assert_eq!(store.total_value_bytes(), 5);

        let keys: Vec<usize> = store.iter().unwrap().map(Result::unwrap).collect();
        assert_eq!(keys, alloc::vec![42]);

        // Enforce OpenSK key and value limits.
        assert_eq!(
            store.insert(MAX_PERSIST_KEY + 1, b"x"),
            Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR)
        );
        let oversized = alloc::vec![0u8; MAX_PERSIST_VALUE_LEN + 1];
        assert_eq!(
            store.insert(1, &oversized),
            Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR)
        );

        store.remove(42).unwrap();
        assert!(store.is_empty());
        assert_eq!(store.find(42).unwrap(), None);
    }
}
