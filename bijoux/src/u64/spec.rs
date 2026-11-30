//! Verus specification and proofs for bijou64.
//!
//! This is ghost code. It is erased from the compiled output and checked
//! by `cargo verus verify -p bijoux --features verus`.
//!
//! [`model`] transcribes the [bijou64 specification][spec] into Verus:
//! tiers, big-endian payloads, `encode` and `decode`. [`model::lemma`]
//! holds facts about those definitions. [`tests`] checks both against the
//! specification's tables and test vectors.
//!
//! [spec]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md
#![allow(missing_docs, unreachable_pub, clippy::all, clippy::pedantic)]

pub mod model;
mod tests;

pub use model::{be_bytes, be_value, decode, encode, zeros, DecodeOutcome};
