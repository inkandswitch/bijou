//! Verus specification and proofs for the bijou family.
//!
//! This is ghost code. It is erased from the compiled output and checked
//! by `cargo verus verify -p bijoux --features verus`.
//!
//! # What is proved
//!
//! [`model`] transcribes the bijou specifications into Verus. The three
//! unsigned formats differ only in their number of multi-byte tiers, so
//! the model takes that count as a parameter: one definition of
//! `encode` and `decode` covers bijou32 (4 tiers), bijou64 (8) and
//! bijou128 (16). [`properties`] proves, for every tier count, that
//! `encode` and `decode` are mutually inverse. [`zigzag`] does the same
//! for the signed formats, which are zigzag composed with the unsigned
//! ones.
//!
//! Each format module (`u32`, `u64`, `u128`, `i32`, `i64`, `i128`) has
//! its own `spec` submodule. That is the bridge between the Rust and the
//! model: it fixes the tier count, shows that the `OFFSETS` and `BOUNDS`
//! tables are the model's, and states what `EncodedUxx` means as a byte
//! sequence. The Rust functions `encoded_len`, `encoded_bytes`,
//! `as_slice` and `decode` carry postconditions in the model's terms, so
//! the theorems here apply to them.
//!
//! # What is trusted
//!
//! See the `spec` submodule of each format module. In short:
//! `to_be_bytes` and `from_be_bytes` for `u32`, `u64` and `u128`, and
//! `u128::leading_zeros`, for which `vstd` has no specification.
//!
//! # Layout
//!
//! | Module | Contents |
//! |---|---|
//! | [`model`] | the format, for any tier count: tiers, payload bytes, `encode`, `decode` |
//! | [`model::lemma`] | facts about those definitions |
//! | [`properties`] | theorems about the unsigned formats |
//! | [`zigzag`] | the signed formats and their theorems |
//! | [`exec`] | lemmas that serve the Rust functions |
#![allow(missing_docs, unreachable_pub, clippy::all, clippy::pedantic)]

pub mod exec;
pub mod model;
pub mod properties;
pub mod zigzag;

use vstd::prelude::*;

verus! {

/// A type stub so that Verus accepts `EncodedUxx: IntoIterator`. It says
/// nothing about behaviour. Iteration is outside the verified surface.
#[allow(missing_debug_implementations)]
#[verifier::external_type_specification]
#[verifier::external_body]
#[verifier::reject_recursive_types(T)]
pub struct ExArrayIntoIter<T, const N: usize>(core::array::IntoIter<T, N>);

} // verus!
