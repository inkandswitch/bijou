#!/usr/bin/env python3
"""Generate bijoux/src/i{32,64,128}/spec.rs, the signed Verus bridges.

The three bridges differ only in the integer width, so they are stamped
from one template.

Usage: run scripts/verus/generate.sh from the repository root.
"""
import pathlib

BRIDGE = '''//! The bridge between `i{B}.rs` and the signed bijou model, at {T} tiers.
//!
//! This is ghost code. It is erased from the compiled output and checked
//! by `cargo verus verify -p bijoux --features verus`. It is generated
//! from one template for all three signed widths.
//!
//! bijou{B}s is zigzag composed with bijou{B}, in the specification and
//! in the Rust. The signed model and its theorems live in
//! [`crate::spec::zigzag`]. This module fixes the tier count at {T} and
//! proves that the Rust's branchless `zigzag` and `unzigzag` compute the
//! model's. With those, the signed functions inherit their
//! postconditions from `u{B}`'s.
//!
//! Nothing here is trusted beyond what `u{B}` trusts.
#![allow(missing_docs, unreachable_pub, clippy::all, clippy::pedantic)]

use vstd::{{
    arithmetic::power2::lemma2_to64,
    bits::lemma_u{B}_shl_is_mul,
    prelude::*,
}};

use crate::spec::{{model::DecodeOutcome, zigzag as zz}};

pub use crate::spec::zigzag::{{unzigzag, zigzag}};

verus! {{

/// bijou{B}s has {T} multi-byte tiers, like bijou{B}.
pub open spec fn tiers() -> nat {{
    {T}
}}

/// The encoding of `v`.
pub open spec fn encode(v: i{B}) -> Seq<u8> {{
    zz::encode_s(tiers(), v as int)
}}

/// The decoding of `s`.
pub open spec fn decode(s: Seq<u8>) -> DecodeOutcome {{
    zz::decode_s(tiers(), s)
}}

// ---------------------------------------------------------------------
// `EncodedI{B}` as a sequence of bytes
// ---------------------------------------------------------------------

impl super::EncodedI{B} {{
    /// The wrapped unsigned encoding is well formed.
    pub closed spec fn wf(&self) -> bool {{
        self.0.wf()
    }}

    /// The encoded bytes, which are the wrapped unsigned encoding's.
    pub closed spec fn view(&self) -> Seq<u8> {{
        self.0.view()
    }}

    /// Opens the closed spec fns for the parent module.
    pub(super) proof fn lemma_fields(&self)
        ensures
            self.wf() == self.0.wf(),
            self.view() == self.0.view(),
    {{
    }}
}}

// ---------------------------------------------------------------------
// The bit tricks
// ---------------------------------------------------------------------

/// `(n << 1) ^ (n >> {B1})`, read as a `u{B}`, is the model's zigzag. The
/// arithmetic shift smears the sign bit into a mask that flips every bit
/// of `n << 1` exactly when `n` is negative.
pub proof fn zigzag_bits(n: i{B})
    ensures
        (((n << 1) ^ (n >> {B1})) as u{B}) as int == zigzag(n as int),
{{
    if n >= 0 {{
        assert(n >= 0 ==> ((n << 1) ^ (n >> {B1})) as u{B} == ((n as u{B}) << 1u{B})) by (bit_vector);
        lemma2_to64();
        lemma_u{B}_shl_is_mul(n as u{B}, 1);
    }} else {{
        // Negative: the result is `2 · !n + 1`, and `!n = -n - 1`.
        assert(n < 0 ==> ((n << 1) ^ (n >> {B1})) as u{B} == ((((!n) as u{B}) << 1u{B}) | 1u{B}))
            by (bit_vector);
        assert(add(n, !n) == -1i{B}) by (bit_vector);
        assert(n < 0 ==> !n >= 0) by (bit_vector);
        let x = (!n) as u{B};
        assert(x < 0x{HALF:X}u{B} ==> (x << 1u{B}) | 1u{B} == add(x << 1u{B}, 1u{B})) by (bit_vector);
        lemma2_to64();
        lemma_u{B}_shl_is_mul(x, 1);
    }}
}}

/// `((u >> 1) as i{B}) ^ -((u & 1) as i{B})` is the model's unzigzag. The
/// low bit selects between the halved value and its bitwise complement.
pub proof fn unzigzag_bits(u: u{B})
    ensures
        (((u >> 1u{B}) as i{B}) ^ sub(0i{B}, (u & 1u{B}) as i{B})) as int == unzigzag(u as int),
{{
    let h = (u >> 1u{B}) as i{B};
    assert(h >= 0 && h as int == u as int / 2) by {{
        assert((u >> 1u{B}) < 0x{HALF:X}u{B}) by (bit_vector);
        assert(u >> 1u{B} == u / 2) by (bit_vector);
    }}
    assert(u & 1u{B} == u % 2) by (bit_vector);
    if u % 2 == 0 {{
        assert((u & 1u{B}) == 0 ==> (h ^ sub(0i{B}, (u & 1u{B}) as i{B})) == h) by (bit_vector);
    }} else {{
        assert((u & 1u{B}) == 1 ==> (h ^ sub(0i{B}, (u & 1u{B}) as i{B})) == !h) by (bit_vector);
        assert(add(h, !h) == -1i{B}) by (bit_vector);
    }}
}}

}} // verus!
'''

for b in (32, 64, 128):
    t = b // 8
    out = BRIDGE.format(B=b, B1=b - 1, T=t, HALF=1 << (b - 1))
    p = pathlib.Path(f"bijoux/src/i{b}/spec.rs")
    p.parent.mkdir(exist_ok=True)
    p.write_text(out)
    print("wrote", p)
