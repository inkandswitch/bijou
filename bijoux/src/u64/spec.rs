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
//! [`properties`] proves that the format is a bijection. `decode(encode(v))`
//! is `Ok(v, len)` for every `v`, and every successful `decode(s)`
//! re-encodes to exactly the bytes it consumed. This is the
//! specification's [canonical by construction][spec-canonicality] claim.
//!
//! [spec]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md
//! [spec-canonicality]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#canonicality
#![allow(missing_docs, unreachable_pub, clippy::all, clippy::pedantic)]

pub mod model;
pub mod properties;
mod tests;

pub use model::{be_bytes, be_value, decode, encode, zeros, DecodeOutcome};
