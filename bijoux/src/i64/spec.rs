//! The bridge between `i64.rs` and the signed bijou model, at 8 tiers.
//!
//! This is ghost code. It is erased from the compiled output and checked
//! by `cargo verus verify -p bijoux --features verus`. It is generated
//! from one template for all three signed widths.
//!
//! bijou64s is zigzag composed with bijou64, in the specification and
//! in the Rust. The signed model and its theorems live in
//! [`crate::spec::zigzag`]. This module fixes the tier count at 8 and
//! proves that the Rust's branchless `zigzag` and `unzigzag` compute the
//! model's. With those, the signed functions inherit their
//! postconditions from `u64`'s.
//!
//! Nothing here is trusted beyond what `u64` trusts.
#![allow(missing_docs, unreachable_pub, clippy::all, clippy::pedantic)]

use vstd::{arithmetic::power2::lemma2_to64, bits::lemma_u64_shl_is_mul, prelude::*};

use crate::spec::{model::DecodeOutcome, zigzag as zz};

pub use crate::spec::zigzag::{unzigzag, zigzag};

verus! {

/// bijou64s has 8 multi-byte tiers, like bijou64.
pub open spec fn tiers() -> nat {
    8
}

/// The encoding of `v`.
pub open spec fn encode(v: i64) -> Seq<u8> {
    zz::encode_s(tiers(), v as int)
}

/// The decoding of `s`.
pub open spec fn decode(s: Seq<u8>) -> DecodeOutcome {
    zz::decode_s(tiers(), s)
}

// ---------------------------------------------------------------------
// `EncodedI64` as a sequence of bytes
// ---------------------------------------------------------------------
impl super::EncodedI64 {
    /// The wrapped unsigned encoding is well formed.
    pub closed spec fn wf(&self) -> bool {
        self.0.wf()
    }

    /// The encoded bytes, which are the wrapped unsigned encoding's.
    pub closed spec fn view(&self) -> Seq<u8> {
        self.0.view()
    }

    /// Opens the closed spec fns for the parent module.
    pub(super) proof fn lemma_fields(&self)
        ensures
            self.wf() == self.0.wf(),
            self.view() == self.0.view(),
    {
    }
}

// ---------------------------------------------------------------------
// The bit tricks
// ---------------------------------------------------------------------
/// `(n << 1) ^ (n >> 63)`, read as a `u64`, is the model's zigzag. The
/// arithmetic shift smears the sign bit into a mask that flips every bit
/// of `n << 1` exactly when `n` is negative.
pub proof fn zigzag_bits(n: i64)
    ensures
        (((n << 1) ^ (n >> 63)) as u64) as int == zigzag(n as int),
{
    if n >= 0 {
        assert(n >= 0 ==> ((n << 1) ^ (n >> 63)) as u64 == ((n as u64) << 1u64)) by (bit_vector);
        lemma2_to64();
        lemma_u64_shl_is_mul(n as u64, 1);
    } else {
        // Negative: the result is `2 · !n + 1`, and `!n = -n - 1`.
        assert(n < 0 ==> ((n << 1) ^ (n >> 63)) as u64 == ((((!n) as u64) << 1u64) | 1u64))
            by (bit_vector);
        assert(add(n, !n) == -1i64) by (bit_vector);
        assert(n < 0 ==> !n >= 0) by (bit_vector);
        let x = (!n) as u64;
        assert(x < 0x8000000000000000u64 ==> (x << 1u64) | 1u64 == add(x << 1u64, 1u64))
            by (bit_vector);
        lemma2_to64();
        lemma_u64_shl_is_mul(x, 1);
    }
}

/// `((u >> 1) as i64) ^ -((u & 1) as i64)` is the model's unzigzag. The
/// low bit selects between the halved value and its bitwise complement.
pub proof fn unzigzag_bits(u: u64)
    ensures
        (((u >> 1u64) as i64) ^ sub(0i64, (u & 1u64) as i64)) as int == unzigzag(u as int),
{
    let h = (u >> 1u64) as i64;
    assert(h >= 0 && h as int == u as int / 2) by {
        assert((u >> 1u64) < 0x8000000000000000u64) by (bit_vector);
        assert(u >> 1u64 == u / 2) by (bit_vector);
    }
    assert(u & 1u64 == u % 2) by (bit_vector);
    if u % 2 == 0 {
        assert((u & 1u64) == 0 ==> (h ^ sub(0i64, (u & 1u64) as i64)) == h) by (bit_vector);
    } else {
        assert((u & 1u64) == 1 ==> (h ^ sub(0i64, (u & 1u64) as i64)) == !h) by (bit_vector);
        assert(add(h, !h) == -1i64) by (bit_vector);
    }
}

} // verus!
