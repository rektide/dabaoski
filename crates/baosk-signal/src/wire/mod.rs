//! Wire encoding modules gated by compile-time Cargo features:
//! - [`jsonl`] (`wire-jsonl`)
//! - [`kv`] (`wire-kv`)
//! - [`postcard`] (`wire-postcard`)
//! - [`text_cmd`] (shared by `wire-jsonl` and `wire-kv`)

#[cfg(any(feature = "wire-jsonl", feature = "wire-kv"))]
pub(crate) mod buf;

#[cfg(any(feature = "wire-jsonl", feature = "wire-kv"))]
pub mod text_cmd;

#[cfg(feature = "wire-jsonl")]
pub mod jsonl;

#[cfg(feature = "wire-kv")]
pub mod kv;

#[cfg(feature = "wire-postcard")]
pub mod postcard;
