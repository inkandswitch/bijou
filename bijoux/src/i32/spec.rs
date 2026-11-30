//! The bridge between `i32.rs` and the signed bijou model, at 4 tiers.
//!
//! This is ghost code. It is erased from the compiled output and checked
//! by `cargo verus verify -p bijoux --features verus`. It is generated
//! from one template for all three signed widths.
//!
//! bijou32s is zigzag composed with bijou32, in the specification and
//! in the Rust. The signed model and its theorems live in
//! [`crate::spec::zigzag`]. This module fixes the tier count at 4 and
//! proves that the Rust's branchless `zigzag` and `unzigzag` compute the
//! model's. With those, the signed functions inherit their
//! postconditions from `u32`'s.
//!
//! Nothing here is trusted beyond what `u32` trusts.
#![allow(missing_docs, unreachable_pub, clippy::all, clippy::pedantic)]

use vstd::{arithmetic::power2::lemma2_to64, bits::lemma_u32_shl_is_mul, prelude::*};

use crate::spec::{model::DecodeOutcome, zigzag as zz};

pub use crate::spec::zigzag::{unzigzag, zigzag};

verus! {

/// bijou32s has 4 multi-byte tiers, like bijou32.
pub open spec fn tiers() -> nat {
    4
}

/// The encoding of `v`.
pub open spec fn encode(v: i32) -> Seq<u8> {
    zz::encode_s(tiers(), v as int)
}

/// The decoding of `s`.
pub open spec fn decode(s: Seq<u8>) -> DecodeOutcome {
    zz::decode_s(tiers(), s)
}

// ---------------------------------------------------------------------
// `EncodedI32` as a sequence of bytes
// ---------------------------------------------------------------------
impl super::EncodedI32 {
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
/// `(n << 1) ^ (n >> 31)`, read as a `u32`, is the model's zigzag. The
/// arithmetic shift smears the sign bit into a mask that flips every bit
/// of `n << 1` exactly when `n` is negative.
pub proof fn zigzag_bits(n: i32)
    ensures
        (((n << 1) ^ (n >> 31)) as u32) as int == zigzag(n as int),
{
    if n >= 0 {
        assert(n >= 0 ==> ((n << 1) ^ (n >> 31)) as u32 == ((n as u32) << 1u32)) by (bit_vector);
        lemma2_to64();
        lemma_u32_shl_is_mul(n as u32, 1);
    } else {
        // Negative: the result is `2 · !n + 1`, and `!n = -n - 1`.
        assert(n < 0 ==> ((n << 1) ^ (n >> 31)) as u32 == ((((!n) as u32) << 1u32) | 1u32))
            by (bit_vector);
        assert(add(n, !n) == -1i32) by (bit_vector);
        assert(n < 0 ==> !n >= 0) by (bit_vector);
        let x = (!n) as u32;
        assert(x < 0x80000000u32 ==> (x << 1u32) | 1u32 == add(x << 1u32, 1u32)) by (bit_vector);
        lemma2_to64();
        lemma_u32_shl_is_mul(x, 1);
    }
}

/// `((u >> 1) as i32) ^ -((u & 1) as i32)` is the model's unzigzag. The
/// low bit selects between the halved value and its bitwise complement.
pub proof fn unzigzag_bits(u: u32)
    ensures
        (((u >> 1u32) as i32) ^ sub(0i32, (u & 1u32) as i32)) as int == unzigzag(u as int),
{
    let h = (u >> 1u32) as i32;
    assert(h >= 0 && h as int == u as int / 2) by {
        assert((u >> 1u32) < 0x80000000u32) by (bit_vector);
        assert(u >> 1u32 == u / 2) by (bit_vector);
    }
    assert(u & 1u32 == u % 2) by (bit_vector);
    if u % 2 == 0 {
        assert((u & 1u32) == 0 ==> (h ^ sub(0i32, (u & 1u32) as i32)) == h) by (bit_vector);
    } else {
        assert((u & 1u32) == 1 ==> (h ^ sub(0i32, (u & 1u32) as i32)) == !h) by (bit_vector);
        assert(add(h, !h) == -1i32) by (bit_vector);
    }
}

} // verus!
