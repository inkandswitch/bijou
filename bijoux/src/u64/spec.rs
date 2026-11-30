//! Verus specification and proofs for bijou64.
//!
//! This is ghost code. It is erased from the compiled output and checked
//! by `cargo verus verify -p bijoux --features verus`.
//!
//! # What is proved
//!
//! [`model`] transcribes the [bijou64 specification][spec] into Verus:
//! tiers, big-endian payloads, `encode` and `decode`. [`properties`]
//! proves that `encode` and `decode` are mutually inverse, so bijou64 is
//! a bijection between `u64` and its encodings. This is the
//! specification's [canonical by construction][spec-canonicality] claim.
//!
//! The functions `encoded_len`, `encoded_bytes` and `decode` in `u64.rs`
//! each carry a postcondition stating that they compute `model::encode`
//! or `model::decode`. Through the theorems in [`properties`], the
//! implementation is therefore a bijection too.
//!
//! # What is trusted
//!
//! Two functions in `u64.rs` are `external_body`, which means Verus
//! accepts their postconditions without reading their bodies.
//! `to_be_bytes` asserts that `u64::to_be_bytes` agrees with
//! [`model::be_bytes`] at width 8, and `from_be_bytes` asserts that
//! `u64::from_be_bytes` agrees with [`model::be_value`]. Both are facts
//! about `core` and can be checked against its documentation. Everything
//! else is proved.
//!
//! One type stub and one `external` impl make `EncodedU64: IntoIterator`
//! invisible to Verus. They assert nothing.
//!
//! # Layout
//!
//! | Module | Contents |
//! |---|---|
//! | [`model`] | the format: tiers, payload bytes, `encode`, `decode` |
//! | [`model::lemma`] | facts about those definitions |
//! | [`properties`] | theorems about the format |
//! | [`exec::encode`], [`exec::decode`] | lemmas that serve the Rust functions |
//! | [`tests`] | the specification's tables and test vectors, as proof fns |
//! | this module | the bridge to `u64.rs`: `EncodedU64` as a sequence, and the `OFFSETS`/`BOUNDS` tables as the model's |
//!
//! `model` defines the offset and bound tables as broadcast lemmas, and
//! every other module broadcasts them. Verus does not allow a broadcast
//! lemma to be in scope of the definitions its own proof unfolds, which
//! is why the split falls where it does.
//!
//! [spec]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md
//! [spec-canonicality]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#canonicality
#![allow(missing_docs, unreachable_pub, clippy::all, clippy::pedantic)]

use vstd::prelude::*;

pub mod model;
pub mod properties;
pub mod exec {
    pub mod decode;
    pub mod encode;
}
mod tests;

pub use model::{DecodeOutcome, be_bytes, be_value, decode, encode, zeros};

verus! {

broadcast use {model::offset_table, model::bound_table};

// ---------------------------------------------------------------------
// Bridge: the exec tables are the model's tables
// ---------------------------------------------------------------------

/// `OFFSETS[i]` is `offset(i)`, and `BOUNDS[i]` is `bound(i)`, with one
/// exception. `bound(8)` is `2^64`, which does not fit in a `u64`, so
/// `BOUNDS[8]` holds `u64::MAX` and the code compares against it with
/// `<`.
///
/// This is a broadcast lemma so that exec proofs see `OFFSETS[t]` as
/// `offset(t)` as soon as the term appears.
pub(super) broadcast proof fn offset_table_matches(i: int)
    requires
        0 <= i <= 8,
    ensures
        #[trigger] super::OFFSETS[i] == model::offset(i),
        #[trigger] super::BOUNDS[i] == if i == 8 {
            u64::MAX
        } else {
            model::bound(i) as u64
        },
{
}

// ---------------------------------------------------------------------
// Bridge: `EncodedU64` as a sequence of bytes
// ---------------------------------------------------------------------

impl super::EncodedU64 {
    /// The slice `buf[..len]` is in bounds.
    pub closed spec fn wf(&self) -> bool {
        1 <= self.len <= 9
    }

    /// The encoded bytes, `buf[..len]`, as a sequence.
    ///
    /// This is `closed` because `buf` and `len` are private, and a
    /// `pub open` spec fn may not touch private fields. Public specs on
    /// `EncodedU64`'s methods are stated in terms of this view.
    pub closed spec fn view(&self) -> Seq<u8> {
        self.buf@.subrange(0, self.len as int)
    }

    /// The length of the view.
    pub closed spec fn spec_len(&self) -> int {
        self.len as int
    }

    /// Opens the closed spec fns for the parent module, which owns the
    /// private fields. It has no precondition, so it serves both
    /// construction sites, which establish `wf` from `len`, and use
    /// sites, which get `len` from `wf`.
    pub(super) proof fn lemma_fields(&self)
        ensures
            self.wf() <==> 1 <= self.len <= 9,
            self.spec_len() == self.len as int,
            self.view() == self.buf@.subrange(0, self.len as int),
    {
    }
}

/// A type stub so that Verus accepts `EncodedU64: IntoIterator`. It says
/// nothing about behaviour. Iteration is outside the verified surface.
#[allow(missing_debug_implementations)]
#[verifier::external_type_specification]
#[verifier::external_body]
#[verifier::reject_recursive_types(T)]
pub struct ExArrayIntoIter<T, const N: usize>(core::array::IntoIter<T, N>);

} // verus!
