//! Bijective variable-length encoding for unsigned 32-bit integers.
//!
//! bijou32 (**BIJ**ective **O**ffset **U32**) encodes `u32` values into 1–5
//! bytes using a tag-byte prefix scheme derived from [VARU64], modified with
//! per-tier offsets to achieve **structural canonicality** — each value has
//! exactly one encoding, and each encoding has exactly one value.
//!
//! bijou32 is the narrower sibling of [`bijou64`]: same recurrence, same
//! big-endian payload layout, same canonical-by-construction property,
//! adapted for the `u32` value range with only 4 multi-byte tiers needed.
//! The tag-byte threshold is `252` (vs `bijou64`'s `248`), reserving the
//! upper 4 tag values (`0xFC..=0xFF`) for tiers 1..=4. The wider tier-0
//! range (`0..=251`) means tier-0-heavy distributions encode in slightly
//! fewer bytes than `bijou64` would for the same values.
//!
//! See the [specification](https://github.com/inkandswitch/bijou/blob/main/specs/bijou32.md)
//! for the full format definition, design rationale, and test vectors.
//!
//! # Encoding
//!
//! The first byte determines the encoding:
//!
//! - `0x00..=0xFB` (0–251): the byte _is_ the value. One byte total.
//! - `0xFC..=0xFF` (252–255): length tag. Additional bytes = `tag - 251`.
//!   Payload is big-endian `value - OFFSET[tier]`.
//!
//! The offset for each tier is the first value not representable by the
//! previous tier, making all tier ranges disjoint by construction:
//!
//! ```text
//! ┌───────────┬──────────────────┬─────────────────────────────────────────────────┐
//! │ Tag       │ Additional bytes │ Value range                                     │
//! ├───────────┼──────────────────┼─────────────────────────────────────────────────┤
//! │ 0x00-0xFB │ 0                │ 0 – 251                                         │
//! │ 0xFC      │ 1                │ 252 – 507                                       │
//! │ 0xFD      │ 2                │ 508 – 66,043                                    │
//! │ 0xFE      │ 3                │ 66,044 – 16,843,259                             │
//! │ 0xFF      │ 4                │ 16,843,260 – u32::MAX                           │
//! └───────────┴──────────────────┴─────────────────────────────────────────────────┘
//! ```
//!
//! # Canonicality
//!
//! Unlike [VARU64], which requires a runtime check to reject overlong
//! encodings, bijou32 achieves canonicality structurally: each tier's value
//! range is disjoint, so no byte sequence can decode to a value
//! representable in a shorter form. An "overlong" spelling like
//! `[0xFC, 0x00]` is not a redundant encoding of `0` that must be rejected —
//! it *means* `252`, because the decoder adds the tier offset. There is no
//! check to forget.
//!
//! The decoder still has two (non-canonicality) runtime error conditions:
//! buffer underflow, and arithmetic overflow on tier `4` — the top tier's
//! code space slightly overshoots the type, so its largest payloads map to
//! no value ([`DecodeError::Overflow`]).
//!
//! # Examples
//!
//! ```
//! let mut buf = Vec::new();
//! bijoux::u32::encode(300, &mut buf);
//! assert_eq!(buf, [0xFC, 0x30]); // tag 252, payload 300 - 252 = 48
//!
//! let (value, len) = bijoux::u32::decode(&buf).unwrap();
//! assert_eq!(value, 300);
//! assert_eq!(len, 2);
//! ```
//!
//! # Family
//!
//! bijou32 is one of three width-specialised siblings sharing the same
//! recurrence, big-endian payload layout, and canonical-by-construction
//! property. They differ only in the tag-byte threshold and tier count:
//!
//! - [`bijou64`] — `u64` variant (1–9 bytes, threshold `248`).
//! - [`bijou128`] — wider `u128` variant (1–17 bytes, threshold `240`).
//!
//! [VARU64]: https://github.com/AljoschaMeyer/varu64-rs
//! [`bijou64`]: https://docs.rs/bijou64
//! [`bijou128`]: https://docs.rs/bijou128

#![forbid(unsafe_code)]
// When only the signed feature is on, this module is compiled privately
// as the signed implementation layer; its `pub` items are then not
// externally reachable except via the signed re-exports.
#![cfg_attr(not(feature = "u32"), allow(unreachable_pub))]

#[allow(unused_imports)] // vec! macro used in tests
use alloc::{vec, vec::Vec};

/// Verus bridge to the bijou model, at 4 tiers (ghost code only).
///
/// Gated on `verus_only` as well as the feature. See [`crate::spec`].
#[cfg(all(feature = "verus", verus_only))]
pub mod spec;

#[cfg(feature = "verus")]
use vstd::prelude::*;

/// Maximum number of bytes a `bijou32` encoding can occupy.
#[cfg_attr(feature = "verus", verus_verify)]
pub const MAX_BYTES: usize = 5;

/// Tag byte threshold: values below this are encoded as a single byte.
///
/// Compare with `bijou64::TAG_THRESHOLD = 248`; bijou32 reserves only 4
/// tag values (`0xFC..=0xFF`) since 4 multi-byte tiers suffice to span
/// 32 bits.
#[cfg_attr(feature = "verus", verus_verify)]
const TAG_THRESHOLD: u8 = 252;

/// Number of multi-byte tiers (tags 252–255).
#[cfg_attr(feature = "verus", verus_verify)]
const NUM_TIERS: usize = 4;

/// Computes the tier offset for tier `n`.
///
/// Each tier's offset is the first value not representable by the previous
/// tier. Recurrence: `offset(n) = offset(n-1) + 256^(n-1)` for `n >= 2`,
/// with `offset(1) = 252` and `offset(0) = 0`.
///
/// Test-only. `OFFSETS` and `BOUNDS` are literals so that Verus can
/// treat them as spec values. The `offset_table::recurrence` test pins
/// those literals to this recurrence.
#[cfg(test)]
const fn tier_offset(n: usize) -> u32 {
    if n == 0 {
        return 0;
    }
    if n == 1 {
        return TAG_THRESHOLD as u32;
    }

    let mut result = TAG_THRESHOLD as u32;
    let mut power = 1u32; // 256^0
    let mut i = 2;
    while i <= n {
        power = power.saturating_mul(256);
        result = result.saturating_add(power);
        i += 1;
    }
    result
}

/// Per-tier offsets.
///
/// `OFFSETS[t]` is the first value that requires tier `t` (1-indexed).
/// Index 0 is unused (tier 0 values are encoded as the tag byte itself).
#[cfg_attr(feature = "verus", verus_verify)]
const OFFSETS: [u32; NUM_TIERS + 1] = [
    0x0000_0000,
    0x0000_00FC,
    0x0000_01FC,
    0x0001_01FC,
    0x0101_01FC,
];

/// Per-tier upper bounds (exclusive).
///
/// A value belongs to tier `t` if `OFFSETS[t] <= value < BOUNDS[t]`.
/// `BOUNDS[t] == OFFSETS[t + 1]` for tiers 1–3. Tier 4 extends to
/// `u32::MAX` (the decoder handles overflow via `checked_add`).
#[cfg_attr(feature = "verus", verus_verify)]
const BOUNDS: [u32; NUM_TIERS + 1] = [
    0x0000_00FC,
    0x0000_01FC,
    0x0001_01FC,
    0x0101_01FC,
    u32::MAX, // tier 4 extends to u32::MAX
];

/// Returns the encoded length of `value` in bytes (1–5).
///
/// Uses `leading_zeros` (a single `lzcnt`/`clz` instruction on most
/// architectures) to derive a candidate tier from the value's bit-width,
/// then applies at most one comparison to correct for the per-tier
/// offsets. This replaces a 4-arm if/else chain with O(1) arithmetic.
///
/// # Examples
///
/// ```
/// assert_eq!(bijoux::u32::encoded_len(0), 1);
/// assert_eq!(bijoux::u32::encoded_len(251), 1);
/// assert_eq!(bijoux::u32::encoded_len(252), 2);
/// assert_eq!(bijoux::u32::encoded_len(507), 2);
/// assert_eq!(bijoux::u32::encoded_len(508), 3);
/// assert_eq!(bijoux::u32::encoded_len(u32::MAX), 5);
/// ```
#[inline]
#[must_use]
#[cfg_attr(feature = "verus",
    verus_spec(n => ensures n == spec::encode(value).len())
)]
pub const fn encoded_len(value: u32) -> usize {
    proof! {
        broadcast use spec::offset_table_matches;
        spec::encode_len(value);
    }

    // Fast path: tier 0 values (0–251) are the most common in many
    // workloads and need only a single well-predicted comparison.
    if value < BOUNDS[0] {
        return 1;
    }

    // For multi-byte tiers, derive the tier from the value's bit-width
    // via `leading_zeros` (a single `lzcnt`/`clz` instruction on most
    // architectures), then correct with one comparison.
    proof! {
        spec::bit_width_bounds(value);
    }
    let bw = 32 - value.leading_zeros(); // u32, 8..=32 here

    // Same formula as bijou64: `(bw - 1) / 8 + 2`.
    //   bw=8     -> candidate 2 (tier 1, 2 bytes total)
    //   bw=9..16 -> candidate 3 (tier 2, 3 bytes total)
    //   bw=17..24 -> candidate 4 (tier 3, 4 bytes total)
    //   bw=25..32 -> candidate 5 (tier 4, 5 bytes total)
    let candidate = ((bw - 1) / 8 + 2) as usize;

    proof! {
        spec::candidate_tier(value);
    }

    // The candidate can be at most 1 too high because bijou32's tier
    // offsets push the boundary slightly past each power-of-256.
    // One comparison corrects for boundary values.
    //
    // SAFETY (indexing): `candidate ∈ [2, 5]` because `bw ∈ [8, 32]` after
    // the tier-0 early return, so `candidate - 2 ∈ [0, 3]` — always in
    // bounds for the 5-element `BOUNDS` array.
    #[allow(clippy::indexing_slicing)]
    if value < BOUNDS[candidate - 2] {
        candidate - 1
    } else {
        candidate
    }
}

/// Encodes `value` as a `bijou32`, appending bytes to `buf`.
///
/// # Examples
///
/// ```
/// let mut buf = Vec::new();
/// bijoux::u32::encode(42, &mut buf);
/// assert_eq!(buf, [0x2A]);
///
/// buf.clear();
/// bijoux::u32::encode(252, &mut buf);
/// assert_eq!(buf, [0xFC, 0x00]);
/// ```
#[allow(clippy::cast_possible_truncation, clippy::indexing_slicing)]
pub fn encode(value: u32, buf: &mut Vec<u8>) {
    if value < BOUNDS[0] {
        buf.push((value & 0xFF) as u8);
        return;
    }

    let bw = 32 - value.leading_zeros();
    let mut tier = ((bw - 1) / 8 + 1) as usize;
    if value < BOUNDS[tier - 1] {
        tier -= 1;
    }

    let tag = (TAG_THRESHOLD as usize + tier - 1) as u8;
    let payload = (value - OFFSETS[tier]) << (8 * (NUM_TIERS - tier));
    let pb = payload.to_be_bytes();

    let original_len = buf.len();
    buf.extend_from_slice(&[tag, pb[0], pb[1], pb[2], pb[3]]);
    buf.truncate(original_len + tier + 1);
}

/// A stack-allocated bijou32 encoding, carrying its own valid length.
///
/// Returned by [`encoded_bytes`]. Always exposes the correct byte
/// slice via `Deref<Target = [u8]>` and `AsRef<[u8]>`, so callers can
/// never accidentally read past the encoded prefix.
///
/// # Examples
///
/// ```
/// use bijoux::u32::encoded_bytes;
///
/// let enc = encoded_bytes(300);
/// assert_eq!(&*enc, &[0xFC, 0x30]);   // Deref<Target = [u8]>
/// assert_eq!(enc.len(), 2);
/// assert_eq!(enc.as_ref(), &[0xFC, 0x30][..]);
///
/// // Works wherever `&[u8]` is accepted:
/// fn send(bytes: &[u8]) -> usize { bytes.len() }
/// assert_eq!(send(&enc), 2);
///
/// // Iterate the encoded bytes:
/// let collected: Vec<u8> = enc.into_iter().collect();
/// assert_eq!(collected, [0xFC, 0x30]);
/// ```
#[cfg_attr(feature = "verus", verus_verify)]
#[derive(Debug, Clone, Copy)]
pub struct EncodedU32 {
    buf: [u8; MAX_BYTES],
    /// Invariant: `len <= MAX_BYTES`. Stored as `u8` because the value
    /// is always in `1..=5`; the smaller width makes `EncodedU32`
    /// fit in 6 bytes total and `Copy` cheaper.
    len: u8,
}

// We implement `PartialEq`, `Eq`, `Hash`, `PartialOrd`, and `Ord` by
// hand against the encoded byte slice (`self.as_slice()`) rather than
// deriving them on the `(buf, len)` pair. Same rationale as bijou64:
// the trailing `MAX_BYTES - len` bytes of `buf` are always zero, so a
// derived `PartialEq` *would* match — but only because we maintain
// that zero-padding invariant. Comparing the live slice removes that
// subtle coupling, and explicitly compares via the natural lex order
// that bijou guarantees matches numeric order.

impl PartialEq for EncodedU32 {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl Eq for EncodedU32 {}

impl core::hash::Hash for EncodedU32 {
    #[inline]
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.as_slice().hash(state);
    }
}

impl PartialOrd for EncodedU32 {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for EncodedU32 {
    #[inline]
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        // Bijou's lex-order property: byte-lex order = numeric order.
        self.as_slice().cmp(other.as_slice())
    }
}

#[cfg_attr(feature = "verus", verus_verify)]
impl EncodedU32 {
    /// Length of the encoding in bytes (always in `1..=MAX_BYTES`).
    #[inline]
    #[must_use]
    #[cfg_attr(not(feature = "u32"), allow(clippy::trivially_copy_pass_by_ref))]
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    /// Always `false`. Bijou encodings are never empty; the smallest
    /// is a single-byte encoding of value `0`. Included to satisfy
    /// the standard `len`/`is_empty` API pairing.
    #[inline]
    #[must_use]
    #[cfg_attr(
        not(feature = "u32"),
        allow(clippy::trivially_copy_pass_by_ref, clippy::unused_self)
    )]
    pub const fn is_empty(&self) -> bool {
        false
    }

    /// Returns the encoded bytes as a `&[u8]` of the correct length.
    ///
    /// Equivalent to `&*self` or `self.as_ref()`; provided as an
    /// explicit method for callers that prefer it over `Deref`.
    #[inline]
    #[must_use]
    #[allow(clippy::indexing_slicing)] // len is invariant <= MAX_BYTES
    #[cfg_attr(feature = "verus", verus_spec(s =>
        requires self.wf(),
        ensures s@ =~= self.view(),
    ))]
    pub const fn as_slice(&self) -> &[u8] {
        proof! {
            self.lemma_fields();
        }
        self.buf.split_at(self.len as usize).0
    }
}

impl core::ops::Deref for EncodedU32 {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &[u8] {
        self.as_slice()
    }
}

impl AsRef<[u8]> for EncodedU32 {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.as_slice()
    }
}

impl core::borrow::Borrow<[u8]> for EncodedU32 {
    #[inline]
    fn borrow(&self) -> &[u8] {
        self.as_slice()
    }
}

#[cfg_attr(feature = "verus", verus_verify(external))]
impl IntoIterator for EncodedU32 {
    type Item = u8;
    type IntoIter = core::iter::Take<core::array::IntoIter<u8, MAX_BYTES>>;

    fn into_iter(self) -> Self::IntoIter {
        let len = self.len();
        self.buf.into_iter().take(len)
    }
}

impl<'a> IntoIterator for &'a EncodedU32 {
    type Item = &'a u8;
    type IntoIter = core::slice::Iter<'a, u8>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

/// TRUSTED: `u32::to_be_bytes` has no vstd specification. We assert that
/// core's big-endian serialisation agrees with the model's `be_bytes` at
/// width 4. This can be checked against the `u32::to_be_bytes` docs. The
/// model side is checked against the specification's test vectors in
/// `spec/tests.rs`.
#[cfg_attr(feature = "verus", verus_verify(external_body))]
#[cfg_attr(feature = "verus", verus_spec(b =>
    ensures b@ =~= spec::model::be_bytes(value as int, 4),
))]
#[inline]
const fn to_be_bytes(value: u32) -> [u8; 4] {
    value.to_be_bytes()
}

/// Encodes `value` as a stack-allocated [`EncodedU32`].
///
/// This is the alloc-free encoding entry point — the returned value
/// dereferences directly to a `&[u8]` of the correct length, so the
/// caller can pass it anywhere a byte slice is accepted without
/// tracking the length separately.
///
/// Uses `leading_zeros` to derive the tier in O(1) rather than walking
/// an if/else chain. See [`encoded_len`] for the same technique.
///
/// # Examples
///
/// ```
/// let enc = bijoux::u32::encoded_bytes(300);
/// assert_eq!(&*enc, &[0xFC, 0x30]);
///
/// // Use it anywhere a byte slice is accepted:
/// let mut sink = Vec::new();
/// sink.extend_from_slice(&enc);
/// assert_eq!(sink, [0xFC, 0x30]);
/// ```
#[inline]
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::indexing_slicing)]
// The `let encoded = ..` binding exists so that the ghost block after it
// can name the value. Without the feature the block erases, and clippy
// sees a `let` immediately returned.
#[allow(clippy::let_and_return)]
#[cfg_attr(feature = "verus", verus_spec(e =>
   ensures
      e.wf(),
      e.spec_len() == spec::encode(value).len(),
      e.view() =~= spec::encode(value),
))]
pub const fn encoded_bytes(value: u32) -> EncodedU32 {
    if value < BOUNDS[0] {
        let encoded = EncodedU32 {
            buf: [(value & 0xFF) as u8, 0, 0, 0, 0],
            len: 1,
        };
        proof! {
            encoded.lemma_fields();
            spec::small_identity(value);
            assert(value & 0xFF == value) by (bit_vector) requires value < 256;
        }
        return encoded;
    }

    proof! {
        spec::bit_width_bounds(value);
    }
    let bw = 32 - value.leading_zeros();
    let mut tier = ((bw - 1) / 8 + 1) as usize;
    if value < BOUNDS[tier - 1] {
        tier -= 1;
    }

    proof! {
        broadcast use spec::offset_table_matches;
        spec::encode_len(value);
        spec::candidate_tier(value);
        // From here, tier == tier_of(value), so
        // offset(tier) <= value < bound(tier).
    }

    // Shift the payload so its `tier` significant bytes occupy the
    // high `tier` bytes of a u32. After `to_be_bytes()` those bytes
    // land at positions 0..tier, with zeros at positions tier..4 — so
    // the entire 5-byte array can be constructed as one fixed-shape
    // literal that LLVM compiles to a single `bswap` + 5-byte store.
    let tag = (TAG_THRESHOLD as usize + tier - 1) as u8;
    let payload = (value - OFFSETS[tier]) << (8 * (NUM_TIERS - tier));
    let pb = to_be_bytes(payload);

    let encoded = EncodedU32 {
        buf: [tag, pb[0], pb[1], pb[2], pb[3]],
        // Invariant: `tier ∈ [1, 4]` and `2 <= tier + 1 <= MAX_BYTES = 5`,
        // so the cast cannot truncate.
        len: (tier + 1) as u8,
    };

    proof! {
        encoded.lemma_fields();
        spec::tier_width(tier as int);
        spec::payload_shift((value - OFFSETS[tier as int]) as u32, tier as nat);
        spec::shifted_prefix((value - OFFSETS[tier as int]) as int, tier as nat);
    }

    encoded
}

/// TRUSTED: `u32::from_be_bytes` has no vstd specification. We assert that
/// core's big-endian deserialisation agrees with the model's `be_value`.
/// This can be checked against the `u32::from_be_bytes` docs.
#[cfg_attr(feature = "verus", verus_verify(external_body))]
#[cfg_attr(feature = "verus", verus_spec(v =>
    ensures v as int == spec::be_value(bytes@),
))]
#[inline]
const fn from_be_bytes(bytes: [u8; 4]) -> u32 {
    u32::from_be_bytes(bytes)
}

/// Payload of a tier-`t` encoding, from its `t` big-endian bytes padded
/// to the left with `4 - t` zeros.
///
/// This exists so that each `decode` arm carries one proof obligation
/// instead of 4 copies. The padded array is the model's
/// `zeros(4-t) + rest[..t]`, and leading zeros do not change `be_value`.
/// It is always inlined, so the codegen is the same as calling
/// `from_be_bytes` directly.
#[cfg_attr(feature = "verus", verus_spec(p =>
    requires
        1 <= t <= 4,
        rest.len() >= t,
        bytes@ =~= spec::zeros((4 - t) as nat) + rest@.subrange(0, t as int),
    ensures
        p as int == spec::be_value(rest@.subrange(0, t as int)),
))]
#[inline]
#[allow(unused_variables)] // `t`, `rest` are used only in the ghost proof block
const fn payload_from(t: usize, rest: &[u8], bytes: [u8; 4]) -> u32 {
    proof! {
        spec::padded_payload(bytes@, rest@, t as int);
    }
    from_be_bytes(bytes)
}

/// Decodes a `bijou32` from the front of `buf`.
///
/// Returns `(value, bytes_consumed)` on success.
///
/// # Errors
///
/// - [`DecodeError::BufferTooShort`] if `buf` has fewer bytes than the
///   encoding requires.
/// - [`DecodeError::Overflow`] if the input is a tier-4 encoding
///   (first byte `0xFF`) whose 4-byte payload, added to the tier-4
///   offset (`16,843,260`), would exceed `u32::MAX`.
///
/// # Examples
///
/// ```
/// // Single-byte value
/// let (v, n) = bijoux::u32::decode(&[0x2A]).unwrap();
/// assert_eq!((v, n), (42, 1));
///
/// // Multi-byte value with trailing data
/// let (v, n) = bijoux::u32::decode(&[0xFC, 0x30, 0xFF]).unwrap();
/// assert_eq!((v, n), (300, 2));
/// ```
#[inline]
#[allow(clippy::indexing_slicing)] // every index is guarded by the preceding length check
#[cfg_attr(feature = "verus", verus_spec(r =>
    ensures
        r matches Ok((v, n)) ==> spec::decode(buf@) == spec::DecodeOutcome::Ok(v as int, n as nat),
        r matches Err(DecodeError::BufferTooShort) ==> spec::decode(buf@) is TooShort,
        r matches Err(DecodeError::Overflow) ==> spec::decode(buf@) is Overflow,
))]
pub const fn decode(buf: &[u8]) -> Result<(u32, usize), DecodeError> {
    let Some((&tag, rest)) = buf.split_first() else {
        return Err(DecodeError::BufferTooShort);
    };

    if tag < TAG_THRESHOLD {
        return Ok((tag as u32, 1));
    }

    // Read big-endian payload and add tier offset. Each arm checks the
    // length once, then builds a fixed-shape array for `from_be_bytes`,
    // which reconstructs the payload without manual shifts. These arms
    // used to be slice patterns such as `&[a, b, ..]`. Verus does not
    // support `..` in slice patterns. The bounds check and the
    // fixed-size copy are the same.
    //
    // NOTE: bijou64 documents that consolidating these into a single
    // tier-dispatched while-loop pad regressed decode 4–7× on Zen 5 because
    // LLVM specialises each arm here to a fixed-size copy. The same
    // expectation applies at 32 bits — keep the per-tier arms.
    let r = rest;
    let (offset, payload, consumed) = match tag {
        0xFC => {
            if r.is_empty() {
                return Err(DecodeError::BufferTooShort);
            }
            (OFFSETS[1], payload_from(1, r, [0, 0, 0, r[0]]), 2)
        }
        0xFD => {
            if r.len() < 2 {
                return Err(DecodeError::BufferTooShort);
            }
            (OFFSETS[2], payload_from(2, r, [0, 0, r[0], r[1]]), 3)
        }
        0xFE => {
            if r.len() < 3 {
                return Err(DecodeError::BufferTooShort);
            }
            (OFFSETS[3], payload_from(3, r, [0, r[0], r[1], r[2]]), 4)
        }
        // 0xFF — only remaining value since tag >= TAG_THRESHOLD (252)
        _ => {
            if r.len() < 4 {
                return Err(DecodeError::BufferTooShort);
            }
            (OFFSETS[4], payload_from(4, r, [r[0], r[1], r[2], r[3]]), 5)
        }
    };
    proof! {
        broadcast use spec::offset_table_matches;
        let t = (consumed - 1) as int;
        assert(rest@.subrange(0, t) =~= buf@.subrange(1, t + 1));
        spec::decode_arm(buf@, t, payload as int);
    }

    match offset.checked_add(payload) {
        Some(value) => Ok((value, consumed)),
        None => Err(DecodeError::Overflow),
    }
}

/// Iterator over the bijou32-encoded values in `buf`.
///
/// Calling [`decode_iter`] is equivalent to writing the manual cursor
/// loop yourself; it's a convenience for callers who'd rather work
/// with the iterator combinators than slice arithmetic.
///
/// # Behaviour
///
/// - Each `next()` decodes one value at the current cursor position.
/// - On success, yields `Some(Ok(value))` and advances the cursor by
///   the consumed-byte count.
/// - On a decode error (`BufferTooShort` or `Overflow`), yields
///   `Some(Err(_))` and then `None` on every subsequent call (the
///   iterator is fused — it does not retry).
/// - When the input is fully consumed, yields `None`.
///
/// # Examples
///
/// ```
/// use bijoux::u32::{decode_iter, encode};
///
/// let mut buf = Vec::new();
/// for v in [0u32, 42, 300, 65_535] {
///     encode(v, &mut buf);
/// }
///
/// // Collect into a Result<Vec<_>, _> to short-circuit on the first error.
/// let decoded: Result<Vec<u32>, _> = decode_iter(&buf).collect();
/// assert_eq!(decoded.unwrap(), [0, 42, 300, 65_535]);
/// ```
#[derive(Debug)]
#[must_use = "iterators are lazy; consume with for/.collect/.next"]
pub struct DecodeIter<'a> {
    cursor: &'a [u8],
    fused_err: bool,
}

/// Decodes successive `bijou32`-encoded values from `buf`.
///
/// Returns an iterator that yields `Result<u32, DecodeError>` for each
/// encoded value in `buf`, in order. See [`DecodeIter`] for the exact
/// fused-iteration semantics.
#[inline]
pub const fn decode_iter(buf: &[u8]) -> DecodeIter<'_> {
    DecodeIter {
        cursor: buf,
        fused_err: false,
    }
}

impl Iterator for DecodeIter<'_> {
    type Item = Result<u32, DecodeError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.fused_err || self.cursor.is_empty() {
            return None;
        }
        match decode(self.cursor) {
            Ok((value, consumed)) => {
                // SAFETY (indexing): `decode` returns `consumed` only on
                // success, and `consumed <= cursor.len()` is enforced by
                // its internal slice-pattern matches. So splitting at
                // `consumed` is always in bounds.
                self.cursor = match self.cursor.get(consumed..) {
                    Some(rest) => rest,
                    None => &[],
                };
                Some(Ok(value))
            }
            Err(err) => {
                self.fused_err = true;
                Some(Err(err))
            }
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.fused_err || self.cursor.is_empty() {
            return (0, Some(0));
        }
        // Lower bound: at least one more `next()` will produce something
        // (an Ok or an Err) since the cursor is non-empty.
        // Upper bound: every remaining value takes at least 1 byte, so
        // we'll yield at most `cursor.len()` more items.
        (1, Some(self.cursor.len()))
    }
}

impl core::iter::FusedIterator for DecodeIter<'_> {}

/// Decodes every `bijou32`-encoded value in `buf`, returning them as
/// a `Vec<u32>`.
///
/// Equivalent to `decode_iter(buf).collect()` but spells out the
/// short-circuit collect pattern explicitly. The lazy iterator API
/// ([`decode_iter`]) is more appropriate when you might stop early or
/// want to combine with `take`, `filter`, etc.
///
/// # Errors
///
/// Returns the first [`DecodeError`] encountered. The values
/// successfully decoded before the error are discarded — this is an
/// all-or-nothing operation, matching the JS-side `decodeAll`.
///
/// # Examples
///
/// ```
/// use bijoux::u32::{decode_all, encode};
///
/// let mut buf = Vec::new();
/// for v in [0u32, 42, 300, u32::MAX] {
///     encode(v, &mut buf);
/// }
/// assert_eq!(decode_all(&buf).unwrap(), vec![0, 42, 300, u32::MAX]);
/// ```
#[cfg_attr(not(feature = "u32"), allow(dead_code))]
pub fn decode_all(buf: &[u8]) -> Result<Vec<u32>, DecodeError> {
    decode_iter(buf).collect()
}

/// Uniform over tiers, then uniform within the chosen tier.
///
/// A uniform `u32` would almost always land in the top tier (a
/// max-length encoding), so fuzzers would rarely see short encodings or
/// tier boundaries. Weighting tiers equally gives every encoding length
/// the same share. Every generated value is a valid, canonical encoding.
#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for EncodedU32 {
    // `choose_index(NUM_TIERS + 1)` returns `0..=NUM_TIERS`, and both
    // tables have `NUM_TIERS + 1` entries.
    #[allow(clippy::indexing_slicing)]
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let tier = u.choose_index(NUM_TIERS + 1)?;
        let lo = OFFSETS[tier];
        // `BOUNDS[t]` is the exclusive upper bound below the top tier.
        // The top tier runs to `u32::MAX` inclusive.
        let hi = if tier == NUM_TIERS {
            u32::MAX
        } else {
            BOUNDS[tier] - 1
        };
        u.int_in_range(lo..=hi).map(encoded_bytes)
    }
}

/// Errors that can occur when decoding a `bijou32`.
#[cfg_attr(feature = "verus", verus_verify(external_derive))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum DecodeError {
    /// The input buffer is shorter than the encoding requires.
    #[error("buffer too short for bijou32 encoding")]
    BufferTooShort,

    /// The decoded value exceeds `u32::MAX` (tier 4 only).
    #[error("bijou32 tier 4 payload overflows u32")]
    Overflow,
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::needless_range_loop, clippy::panic)]
mod tests {
    use super::*;

    type TestResult = Result<(), DecodeError>;

    mod offset_table {
        use super::*;

        #[test]
        fn recurrence() {
            assert_eq!(OFFSETS[0], 0);
            assert_eq!(OFFSETS[1], u32::from(TAG_THRESHOLD));

            let mut power = 1u32; // 256^0
            for i in 2..=NUM_TIERS {
                power *= 256;
                assert_eq!(
                    OFFSETS[i],
                    OFFSETS[i - 1] + power,
                    "OFFSETS[{i}] does not satisfy recurrence"
                );
            }

            // The tables are literals. The generator above pins them.
            for i in 0..=NUM_TIERS {
                assert_eq!(
                    OFFSETS[i],
                    tier_offset(i),
                    "OFFSETS[{i}] drifted from the recurrence"
                );
            }
            for i in 0..NUM_TIERS {
                assert_eq!(
                    BOUNDS[i],
                    tier_offset(i + 1),
                    "BOUNDS[{i}] drifted from the recurrence"
                );
            }
            assert_eq!(BOUNDS[NUM_TIERS], u32::MAX);
        }

        #[test]
        fn known_values() {
            assert_eq!(OFFSETS[1], 252);
            assert_eq!(OFFSETS[2], 508);
            assert_eq!(OFFSETS[3], 66_044);
            assert_eq!(OFFSETS[4], 16_843_260);
        }

        #[test]
        fn bounds_are_consistent() {
            assert_eq!(BOUNDS[0], OFFSETS[1]);
            for i in 1..NUM_TIERS {
                assert_eq!(
                    BOUNDS[i],
                    OFFSETS[i + 1],
                    "BOUNDS[{i}] should equal OFFSETS[{}]",
                    i + 1
                );
            }
            assert_eq!(BOUNDS[NUM_TIERS], u32::MAX);
        }
    }

    mod round_trip {
        use super::*;

        /// Every tier boundary (min and max) round-trips at the correct length.
        #[test]
        fn all_tier_boundaries() -> TestResult {
            for tier in 1..=NUM_TIERS {
                let min_val = OFFSETS[tier];
                let max_val = if tier < NUM_TIERS {
                    OFFSETS[tier + 1] - 1
                } else {
                    u32::MAX
                };
                let expected_len = 1 + tier;

                for &value in &[min_val, max_val] {
                    let mut buf = Vec::new();
                    encode(value, &mut buf);
                    assert_eq!(
                        buf.len(),
                        expected_len,
                        "tier {tier} value {value}: expected {expected_len} bytes, got {}",
                        buf.len()
                    );

                    let (decoded, consumed) = decode(&buf)?;
                    assert_eq!(decoded, value, "tier {tier} round-trip failed for {value}");
                    assert_eq!(consumed, expected_len);
                }
            }
            Ok(())
        }
    }

    mod errors {
        use super::*;

        #[test]
        fn empty_buffer() {
            assert_eq!(decode(&[]), Err(DecodeError::BufferTooShort));
        }

        #[test]
        fn truncated_at_every_tier() {
            // For each multi-byte tier, provide the tag byte plus one fewer
            // payload byte than required.
            for tier in 1..=NUM_TIERS {
                let tag = u8::try_from(usize::from(TAG_THRESHOLD) + tier - 1).unwrap_or(0xFF);
                let mut buf = vec![tag];
                buf.extend(core::iter::repeat_n(0x00u8, tier - 1));

                assert_eq!(
                    decode(&buf),
                    Err(DecodeError::BufferTooShort),
                    "tier {tier} (tag 0x{tag:02X}) with {}-byte payload \
                     should be BufferTooShort",
                    tier - 1
                );
            }
        }

        #[test]
        fn tier4_overflow() {
            // Tag 0xFF = tier 4, payload = all 0xFF = u32::MAX
            // OFFSETS[4] + u32::MAX overflows.
            let buf = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
            assert_eq!(decode(&buf), Err(DecodeError::Overflow));
        }

        #[test]
        fn tier4_overflow_exact_boundary() -> TestResult {
            // The largest valid payload is `u32::MAX - OFFSETS[4]`.
            // One above that overflows.
            let max_payload = u32::MAX - OFFSETS[4];
            let overflow_payload = max_payload + 1;
            let be = overflow_payload.to_be_bytes();
            let buf = [0xFF, be[0], be[1], be[2], be[3]];
            assert_eq!(decode(&buf), Err(DecodeError::Overflow));

            // One below: the max valid payload should decode to u32::MAX
            let be_max = max_payload.to_be_bytes();
            let buf_max = [0xFF, be_max[0], be_max[1], be_max[2], be_max[3]];
            let (value, consumed) = decode(&buf_max)?;
            assert_eq!(value, u32::MAX);
            assert_eq!(consumed, 5);
            Ok(())
        }

        #[test]
        fn trailing_bytes_not_consumed() -> TestResult {
            let (v, n) = decode(&[0x2A, 0xDE, 0xAD])?;
            assert_eq!((v, n), (42, 1));

            let (v, n) = decode(&[0xFC, 0x30, 0xBE, 0xEF])?;
            assert_eq!((v, n), (300, 2));
            Ok(())
        }

        /// `decode` MUST advance the buffer by at least one byte on
        /// success. A `consumed == 0` would trap a naive streaming
        /// consumer into an infinite spin. See bijou64's equivalent
        /// test for the full rationale.
        #[test]
        fn decode_always_advances() -> TestResult {
            let pad = [0u8; MAX_BYTES + 3]; // enough for any tier
            for first in 0u8..=255u8 {
                let mut buf = Vec::with_capacity(1 + pad.len());
                buf.push(first);
                buf.extend_from_slice(&pad);
                let (_, n) = decode(&buf)?;
                assert!(
                    n >= 1,
                    "decode returned consumed = 0 on first byte {first:#04X}",
                );
            }
            Ok(())
        }
    }

    mod exhaustive {
        use super::*;

        #[test]
        fn tier0() -> TestResult {
            for value in 0..252u32 {
                let mut buf = Vec::new();
                encode(value, &mut buf);
                assert_eq!(buf.len(), 1);
                assert_eq!(buf[0], u8::try_from(value).unwrap_or(0));

                let (decoded, consumed) = decode(&buf)?;
                assert_eq!(decoded, value);
                assert_eq!(consumed, 1);
            }
            Ok(())
        }

        #[test]
        fn tier1() -> TestResult {
            for value in 252..508u32 {
                let mut buf = Vec::new();
                encode(value, &mut buf);
                assert_eq!(buf.len(), 2, "value {value} should encode in 2 bytes");
                assert_eq!(buf[0], 0xFC);

                let (decoded, consumed) = decode(&buf)?;
                assert_eq!(decoded, value, "round-trip failed for {value}");
                assert_eq!(consumed, 2);
            }
            Ok(())
        }

        #[test]
        fn tier2() -> TestResult {
            // Tier 2 spans 508..=66_043.
            for value in 508..66_044u32 {
                let mut buf = Vec::new();
                encode(value, &mut buf);
                assert_eq!(buf.len(), 3, "value {value} should encode in 3 bytes");
                assert_eq!(buf[0], 0xFD);

                let (decoded, consumed) = decode(&buf)?;
                assert_eq!(decoded, value, "round-trip failed for {value}");
                assert_eq!(consumed, 3);
            }
            Ok(())
        }

        #[test]
        fn tier3_exhaustive() -> TestResult {
            // Tier 3 spans 66_044..=16_843_259 — about 16.8M values, 1–2 s on host.
            for value in 66_044u32..=16_843_259u32 {
                let mut buf = Vec::new();
                encode(value, &mut buf);
                assert_eq!(buf.len(), 4, "value {value} should encode in 4 bytes");
                assert_eq!(buf[0], 0xFE);

                let (decoded, consumed) = decode(&buf)?;
                assert_eq!(decoded, value, "round-trip failed for {value}");
                assert_eq!(consumed, 4);
            }
            Ok(())
        }

        #[test]
        fn canonicality_byte_sequence_exhaustive() -> TestResult {
            // Verify that *every* byte sequence (up to a reasonable
            // depth) either decodes canonically or returns an error.
            // For bijou32, "reasonable depth" can include all of tier 3
            // (4-byte encodings, 16M cases).
            let check = |buf: &[u8]| -> TestResult {
                if let Ok((value, consumed)) = decode(buf) {
                    let mut re = Vec::with_capacity(MAX_BYTES);
                    encode(value, &mut re);
                    assert_eq!(
                        re.as_slice(),
                        &buf[..consumed],
                        "non-canonical: decode({:02X?}) = {value}, re-encode = {:02X?}",
                        &buf[..consumed],
                        re
                    );
                }
                Ok(())
            };

            // Tier 0 + tier 1 + tier 2 (256 + 256 + 65,536 = 66,048 cases).
            for b in 0u8..=255u8 {
                check(&[b])?;
            }
            for p in 0u8..=255u8 {
                check(&[0xFC, p])?;
            }
            for p1 in 0u8..=255u8 {
                for p2 in 0u8..=255u8 {
                    check(&[0xFD, p1, p2])?;
                }
            }
            // Tier 3: 16,777,216 cases.
            for p in 0u32..(1u32 << 24) {
                let bytes = p.to_be_bytes();
                check(&[0xFE, bytes[1], bytes[2], bytes[3]])?;
            }
            Ok(())
        }
    }

    mod boundaries {
        use super::*;

        #[test]
        fn offset_triples() -> TestResult {
            for tier in 1..=NUM_TIERS {
                let offset = OFFSETS[tier];
                let tier_len = 1 + tier;
                let prev_len = if tier == 1 { 1 } else { 1 + (tier - 1) };

                // OFFSET[n] - 1: last value of the previous tier
                let below = offset - 1;
                let mut buf = Vec::new();
                encode(below, &mut buf);
                assert_eq!(
                    buf.len(),
                    prev_len,
                    "OFFSETS[{tier}] - 1 = {below}: expected {prev_len} bytes, got {}",
                    buf.len()
                );
                let (v, n) = decode(&buf)?;
                assert_eq!(v, below);
                assert_eq!(n, prev_len);

                // OFFSET[n]: first value of this tier
                buf.clear();
                encode(offset, &mut buf);
                assert_eq!(
                    buf.len(),
                    tier_len,
                    "OFFSETS[{tier}] = {offset}: expected {tier_len} bytes, got {}",
                    buf.len()
                );
                let (v, n) = decode(&buf)?;
                assert_eq!(v, offset);
                assert_eq!(n, tier_len);

                // OFFSET[n] + 1: second value of this tier
                if offset < u32::MAX {
                    buf.clear();
                    encode(offset + 1, &mut buf);
                    assert_eq!(
                        buf.len(),
                        tier_len,
                        "OFFSETS[{tier}] + 1 = {}: expected {tier_len} bytes, got {}",
                        offset + 1,
                        buf.len()
                    );
                    let (v, n) = decode(&buf)?;
                    assert_eq!(v, offset + 1);
                    assert_eq!(n, tier_len);
                }
            }
            Ok(())
        }

        #[test]
        fn all_zero_payloads() -> TestResult {
            for tier in 1..=NUM_TIERS {
                let tag = u8::try_from(usize::from(TAG_THRESHOLD) + tier - 1).unwrap_or(0xFF);
                let mut buf = vec![tag];
                buf.extend(core::iter::repeat_n(0x00u8, tier));

                let (value, consumed) = decode(&buf)?;
                assert_eq!(
                    value, OFFSETS[tier],
                    "tier {tier} all-zeros payload: expected OFFSETS[{tier}] = {}, got {value}",
                    OFFSETS[tier]
                );
                assert_eq!(consumed, 1 + tier);

                let mut re = Vec::new();
                encode(value, &mut re);
                assert_eq!(re, buf, "tier {tier} all-zeros round-trip mismatch");
            }
            Ok(())
        }

        #[test]
        fn all_ones_payloads() -> TestResult {
            for tier in 1..=NUM_TIERS {
                let tag = u8::try_from(usize::from(TAG_THRESHOLD) + tier - 1).unwrap_or(0xFF);
                let mut buf = vec![tag];
                buf.extend(core::iter::repeat_n(0xFFu8, tier));

                let result = decode(&buf);

                if tier < NUM_TIERS {
                    // Tiers 1–3: all-ones payload = 256^tier - 1, so
                    // value = OFFSETS[tier] + (256^tier - 1) = OFFSETS[tier+1] - 1
                    let (value, consumed) = result?;
                    let expected = OFFSETS[tier + 1] - 1;
                    assert_eq!(
                        value, expected,
                        "tier {tier} all-ones payload: expected {expected}, got {value}"
                    );
                    assert_eq!(consumed, 1 + tier);

                    let mut re = Vec::new();
                    encode(value, &mut re);
                    assert_eq!(re, buf, "tier {tier} all-ones round-trip mismatch");
                } else {
                    // Tier 4: all-ones payload = u32::MAX, OFFSETS[4] + u32::MAX overflows
                    assert_eq!(
                        result,
                        Err(DecodeError::Overflow),
                        "tier 4 all-ones should overflow"
                    );
                }
            }
            Ok(())
        }
    }

    mod bijectivity {
        use super::*;

        #[test]
        fn overlong_encoding_decodes_to_different_value() -> TestResult {
            for tier in 1..NUM_TIERS {
                let value = OFFSETS[tier];
                let payload = value - OFFSETS[tier]; // == 0

                let wider_tier = tier + 1;
                let tag = u8::try_from(usize::from(TAG_THRESHOLD) + wider_tier - 1).unwrap_or(0xFF);
                let mut forged = vec![tag];
                let be = payload.to_be_bytes();
                forged.extend_from_slice(be.get(4 - wider_tier..).unwrap_or(&[]));

                let (decoded, _) = decode(&forged)?;

                assert_ne!(
                    decoded, value,
                    "tier {tier}: overlong encoding of {value} decoded back \
                     to {value} — bijectivity violated"
                );
                assert_eq!(
                    decoded, OFFSETS[wider_tier],
                    "tier {tier}: forged payload 0 in tier {wider_tier} should \
                     decode to OFFSETS[{wider_tier}]"
                );
            }
            Ok(())
        }
    }

    mod streaming {
        use super::*;

        #[test]
        fn consecutive_decode() -> TestResult {
            let values: &[(u32, u32)] = &[
                (0, 0),
                (42, 300),
                (252, 508),
                (0x01_0001, u32::MAX),
                (u32::MAX, 0),
            ];

            for &(a, b) in values {
                let mut buf = Vec::new();
                encode(a, &mut buf);
                encode(b, &mut buf);

                let (decoded_a, consumed_a) = decode(&buf)?;
                assert_eq!(decoded_a, a, "first value mismatch for ({a}, {b})");

                let (decoded_b, consumed_b) = decode(&buf[consumed_a..])?;
                assert_eq!(decoded_b, b, "second value mismatch for ({a}, {b})");
                assert_eq!(
                    consumed_a + consumed_b,
                    buf.len(),
                    "total consumed mismatch for ({a}, {b})"
                );
            }
            Ok(())
        }
    }

    mod encoded_bytes {
        use super::*;

        #[test]
        fn agrees_with_encode() {
            let probes: &[u32] = &[
                0,
                1,
                251,
                252,
                507,
                508,
                65_535,
                66_043,
                66_044,
                16_843_259,
                16_843_260,
                1u32 << 24,
                u32::MAX - 1,
                u32::MAX,
            ];
            for &v in probes {
                let enc = encoded_bytes(v);
                let mut via_encode = Vec::new();
                encode(v, &mut via_encode);
                assert_eq!(enc.len(), via_encode.len(), "len mismatch for {v}");
                assert_eq!(&*enc, via_encode.as_slice(), "bytes mismatch for {v}");
            }
        }

        #[test]
        fn deref_asref_as_slice_consistent() {
            let enc = encoded_bytes(300);
            let via_deref: &[u8] = &enc;
            let via_asref: &[u8] = enc.as_ref();
            let via_as_slice: &[u8] = enc.as_slice();
            assert_eq!(via_deref, &[0xFC, 0x30]);
            assert_eq!(via_asref, &[0xFC, 0x30]);
            assert_eq!(via_as_slice, &[0xFC, 0x30]);
        }

        #[test]
        fn into_iter_walks_only_encoded_bytes() {
            let enc = encoded_bytes(300); // 2 bytes
            let collected: Vec<u8> = enc.into_iter().collect();
            assert_eq!(collected, [0xFC, 0x30]);
        }

        #[test]
        fn ref_into_iter_yields_encoded_bytes() {
            let enc = encoded_bytes(300);
            let collected: Vec<u8> = (&enc).into_iter().copied().collect();
            assert_eq!(collected, [0xFC, 0x30]);
        }

        #[test]
        fn copy_semantics() {
            let enc = encoded_bytes(42);
            let dup = enc;
            assert_eq!(&*enc, &[0x2A]);
            assert_eq!(&*dup, &[0x2A]);
        }

        #[test]
        fn is_empty_is_always_false() {
            for v in [0u32, 1, 251, 252, u32::MAX] {
                assert!(!encoded_bytes(v).is_empty(), "is_empty true for {v}");
            }
        }

        #[test]
        fn borrow_impl() {
            use alloc::collections::BTreeMap;
            let mut map: BTreeMap<EncodedU32, &'static str> = BTreeMap::new();
            map.insert(encoded_bytes(42), "the answer");
            assert_eq!(map.get(&[0x2A][..]), Some(&"the answer"));
        }

        #[test]
        fn eq_partial_eq() {
            let a = encoded_bytes(300);
            let b = encoded_bytes(300);
            let c = encoded_bytes(301);
            assert_eq!(a, b);
            assert_ne!(a, c);
        }

        #[test]
        fn round_trip_via_decode() -> TestResult {
            for v in [0u32, 251, 252, 65_535, 1u32 << 24, u32::MAX] {
                let enc = encoded_bytes(v);
                let (decoded, n) = decode(&enc)?;
                assert_eq!(decoded, v);
                assert_eq!(n, enc.len());
            }
            Ok(())
        }
    }

    mod iter {
        use super::*;

        #[test]
        fn empty_buffer() {
            assert_eq!(decode_iter(&[]).next(), None);
        }

        #[test]
        fn round_trip() -> TestResult {
            let values: &[u32] = &[0, 1, 42, 251, 252, 507, 508, 65_535, 1u32 << 24, u32::MAX];
            let mut buf = Vec::new();
            for &v in values {
                encode(v, &mut buf);
            }
            let collected: Result<Vec<u32>, _> = decode_iter(&buf).collect();
            assert_eq!(collected?, values);
            Ok(())
        }

        #[test]
        fn fuses_after_error() {
            // Tag 0xFC with no payload → BufferTooShort.
            let mut iter = decode_iter(&[0xFC]);
            assert_eq!(iter.next(), Some(Err(DecodeError::BufferTooShort)));
            assert_eq!(iter.next(), None, "iter must fuse after error");
            assert_eq!(iter.next(), None, "iter must remain fused");
        }

        #[test]
        fn overflow_error_then_fused() {
            let buf = [0xFFu8; 5];
            let mut iter = decode_iter(&buf);
            assert_eq!(iter.next(), Some(Err(DecodeError::Overflow)));
            assert_eq!(iter.next(), None);
        }

        #[test]
        fn partial_success_then_error() {
            let mut iter = decode_iter(&[0x42, 0xFC]);
            assert_eq!(iter.next(), Some(Ok(0x42)));
            assert_eq!(iter.next(), Some(Err(DecodeError::BufferTooShort)));
            assert_eq!(iter.next(), None);
        }

        #[test]
        fn size_hint() {
            let empty = decode_iter(&[]);
            assert_eq!(empty.size_hint(), (0, Some(0)));

            let with_data = decode_iter(&[0x42, 0x99]);
            assert_eq!(with_data.size_hint(), (1, Some(2)));

            let mut errored = decode_iter(&[0xFC]);
            let _ = errored.next();
            assert_eq!(errored.size_hint(), (0, Some(0)));
        }

        #[test]
        fn composable_with_combinators() {
            let mut buf = Vec::new();
            for v in [10u32, 20, 30, 40, 50] {
                encode(v, &mut buf);
            }
            let sum: u32 = decode_iter(&buf).filter_map(Result::ok).sum();
            assert_eq!(sum, 150);

            let first_two: Vec<_> = decode_iter(&buf).take(2).filter_map(Result::ok).collect();
            assert_eq!(first_two, [10, 20]);
        }
    }

    mod decode_all {
        use super::*;

        #[test]
        fn empty_buffer() -> TestResult {
            assert_eq!(decode_all(&[])?, Vec::<u32>::new());
            Ok(())
        }

        #[test]
        fn round_trip() -> TestResult {
            let values: &[u32] = &[0, 42, 300, 65_535, 1u32 << 24, u32::MAX];
            let mut buf = Vec::new();
            for &v in values {
                encode(v, &mut buf);
            }
            assert_eq!(decode_all(&buf)?, values);
            Ok(())
        }

        #[test]
        fn short_circuits_on_first_error() {
            assert_eq!(decode_all(&[0x42, 0xFC]), Err(DecodeError::BufferTooShort));
        }

        #[test]
        fn overflow_propagates() {
            assert_eq!(decode_all(&[0xFF; 5]), Err(DecodeError::Overflow));
        }

        #[test]
        fn agrees_with_decode_iter_collect() {
            let inputs: &[&[u8]] = &[&[], &[0x00], &[0x42, 0xFC, 0x34], &[0xFC]];
            for &input in inputs {
                let via_iter: Result<Vec<u32>, _> = decode_iter(input).collect();
                let via_all = decode_all(input);
                assert_eq!(via_iter, via_all, "disagreement on {input:02X?}");
            }
        }
    }

    mod encode_api {
        use super::*;

        #[test]
        fn appends_to_non_empty_buffer() -> TestResult {
            let mut buf = vec![0xDE, 0xAD];
            encode(300, &mut buf);

            assert_eq!(&buf[..2], &[0xDE, 0xAD]);

            let (value, consumed) = decode(&buf[2..])?;
            assert_eq!(value, 300);
            assert_eq!(consumed, 2);
            assert_eq!(buf.len(), 4);
            Ok(())
        }

        /// `MAX_BYTES` must equal the actual worst-case encoded length.
        /// `u32::MAX` is the worst case, so this single input fully covers
        /// the invariant. Guards against a future tier-layout change that
        /// updates `MAX_BYTES` but not the encoder (or vice versa).
        #[test]
        fn max_bytes_equals_encoded_len_of_max() {
            let mut buf = Vec::new();
            encode(u32::MAX, &mut buf);
            assert_eq!(
                buf.len(),
                MAX_BYTES,
                "MAX_BYTES disagrees with encode(u32::MAX).len()"
            );
            assert_eq!(encoded_len(u32::MAX), MAX_BYTES);
            assert_eq!(encoded_bytes(u32::MAX).len(), MAX_BYTES);
        }
    }

    mod test_vectors {
        use super::*;

        /// Hand-verified test vectors. Replicate these in any second
        /// implementation to verify encoding compatibility.
        const VECTORS: &[(u32, &[u8])] = &[
            // Tier 0: single byte
            (0, &[0x00]),
            (1, &[0x01]),
            (42, &[0x2A]),
            (251, &[0xFB]),
            // Tier 1: tag 0xFC + 1 byte
            (252, &[0xFC, 0x00]),
            (300, &[0xFC, 0x30]),
            (507, &[0xFC, 0xFF]),
            // Tier 2: tag 0xFD + 2 bytes
            (508, &[0xFD, 0x00, 0x00]),
            (65_535, &[0xFD, 0xFE, 0x03]),
            (66_043, &[0xFD, 0xFF, 0xFF]),
            // Tier 3: tag 0xFE + 3 bytes
            (66_044, &[0xFE, 0x00, 0x00, 0x00]),
            (16_843_259, &[0xFE, 0xFF, 0xFF, 0xFF]),
            // Tier 4: tag 0xFF + 4 bytes
            (16_843_260, &[0xFF, 0x00, 0x00, 0x00, 0x00]),
            (u32::MAX, &[0xFF, 0xFE, 0xFE, 0xFE, 0x03]),
        ];

        #[test]
        fn encode_vectors() {
            for &(value, expected) in VECTORS {
                let mut buf = Vec::new();
                super::encode(value, &mut buf);
                assert_eq!(
                    buf.as_slice(),
                    expected,
                    "encode({value}) mismatch: got {buf:02X?}, expected {expected:02X?}"
                );
            }
        }

        #[test]
        fn decode_vectors() -> TestResult {
            for &(expected_value, bytes) in VECTORS {
                let (value, consumed) = super::decode(bytes)?;
                assert_eq!(
                    value, expected_value,
                    "decode({bytes:02X?}): got {value}, expected {expected_value}"
                );
                assert_eq!(consumed, bytes.len());
            }
            Ok(())
        }
    }

    #[cfg(feature = "bolero")]
    mod property {
        use super::*;

        /// `Hash` feeds exactly what the borrowed `[u8]` would. This is the
        /// `Borrow<[u8]>` contract that lets a `HashMap<EncodedU32, _>` be
        /// queried by `&[u8]`.
        #[test]
        #[cfg_attr(miri, ignore)]
        fn hash_matches_borrowed_slice() {
            bolero::check!()
                .with_arbitrary::<EncodedU32>()
                .for_each(|enc| {
                    assert_eq!(
                        crate::test_utils::hash_stream(enc),
                        crate::test_utils::hash_stream(enc.as_slice())
                    );
                });
        }

        /// `PartialOrd` agrees with `Ord` (total: never `None`).
        #[test]
        #[cfg_attr(miri, ignore)]
        fn partial_cmp_matches_cmp() {
            bolero::check!()
                .with_arbitrary::<(EncodedU32, EncodedU32)>()
                .for_each(|(a, b)| {
                    assert_eq!(a.partial_cmp(b), Some(a.cmp(b)));
                });
        }

        /// Every `Arbitrary` encoding decodes, consumes exactly its own
        /// length, and re-encodes to itself (i.e. it is canonical).
        #[test]
        #[cfg_attr(miri, ignore)]
        fn arbitrary_encoded_is_canonical() {
            bolero::check!()
                .with_arbitrary::<EncodedU32>()
                .for_each(|enc| {
                    let Ok((value, consumed)) = decode(enc) else {
                        panic!("arbitrary EncodedU32 must decode: {enc:?}");
                    };
                    assert_eq!(consumed, enc.len());
                    assert_eq!(encoded_bytes(value), *enc);
                });
        }

        #[test]
        #[cfg_attr(miri, ignore)]
        fn round_trip() {
            bolero::check!().with_arbitrary::<u32>().for_each(|&value| {
                let mut buf = Vec::new();
                encode(value, &mut buf);
                let (decoded, consumed) = decode(&buf).unwrap_or_else(|e| {
                    panic!("round-trip decode failed for {value}: {e}");
                });
                assert_eq!(decoded, value, "round-trip failed for {value}");
                assert_eq!(consumed, buf.len());
            });
        }

        #[test]
        #[cfg_attr(miri, ignore)]
        fn encoded_len_matches() {
            bolero::check!().with_arbitrary::<u32>().for_each(|&value| {
                let mut buf = Vec::new();
                encode(value, &mut buf);
                assert_eq!(encoded_len(value), buf.len());
            });
        }

        #[test]
        #[cfg_attr(miri, ignore)]
        fn encoded_bytes_matches() {
            bolero::check!().with_arbitrary::<u32>().for_each(|&value| {
                let mut buf = Vec::new();
                encode(value, &mut buf);
                let enc = encoded_bytes(value);
                assert_eq!(&*enc, buf.as_slice(), "value {value}");
            });
        }

        #[test]
        #[cfg_attr(miri, ignore)]
        fn decode_never_panics() {
            bolero::check!()
                .with_arbitrary::<Vec<u8>>()
                .for_each(|buf| {
                    let _ = decode(buf);
                });
        }

        #[test]
        #[cfg_attr(miri, ignore)]
        fn decode_always_advances() {
            bolero::check!()
                .with_arbitrary::<Vec<u8>>()
                .for_each(|buf| {
                    if let Ok((_, consumed)) = decode(buf) {
                        assert!(consumed >= 1, "decode of {buf:02X?} returned consumed = 0");
                    }
                });
        }

        #[test]
        #[cfg_attr(miri, ignore)]
        fn lexicographic_order() {
            bolero::check!()
                .with_arbitrary::<(u32, u32)>()
                .for_each(|&(a, b)| {
                    let enc_a = encoded_bytes(a);
                    let enc_b = encoded_bytes(b);
                    let slice_a: &[u8] = &enc_a;
                    let slice_b: &[u8] = &enc_b;
                    assert_eq!(
                        a.cmp(&b),
                        slice_a.cmp(slice_b),
                        "order mismatch: {a} vs {b}, \
                         encoded {slice_a:02X?} vs {slice_b:02X?}",
                    );
                });
        }

        #[test]
        #[cfg_attr(miri, ignore)]
        fn bijective() {
            bolero::check!()
                .with_arbitrary::<Vec<u8>>()
                .for_each(|buf| {
                    if let Ok((value, consumed)) = decode(buf) {
                        let mut re_encoded = Vec::new();
                        encode(value, &mut re_encoded);
                        assert_eq!(
                            re_encoded.as_slice(),
                            buf.get(..consumed).unwrap_or_default(),
                            "bijection violated: decode({:02X?}) = {value}, \
                             re-encode = {:02X?}",
                            buf.get(..consumed).unwrap_or_default(),
                            re_encoded
                        );
                    }
                });
        }

        /// Whole-stream roundtrip: a packed stream of N arbitrary values
        /// decodes back to exactly those N values.
        ///
        /// `forall xs. decode_all(concat(map(encode, xs))) == Ok(xs)`
        #[test]
        #[cfg_attr(miri, ignore)]
        fn decode_all_roundtrips_arbitrary_streams() {
            bolero::check!()
                .with_arbitrary::<Vec<u32>>()
                .for_each(|xs| {
                    let mut buf = Vec::new();
                    for &x in xs {
                        encode(x, &mut buf);
                    }
                    assert_eq!(decode_all(&buf).as_deref(), Ok(xs.as_slice()));
                });
        }

        /// Oracle: `decode_iter` must behave exactly like the hand-rolled
        /// cursor loop it replaces, on arbitrary (possibly malformed)
        /// bytes — same successful prefix, same first error, then stop.
        #[test]
        #[cfg_attr(miri, ignore)]
        fn decode_iter_matches_manual_cursor() {
            bolero::check!()
                .with_arbitrary::<Vec<u8>>()
                .for_each(|buf| {
                    let via_iter: Vec<Result<u32, DecodeError>> = decode_iter(buf).collect();

                    let mut manual = Vec::new();
                    let mut cursor: &[u8] = buf;
                    loop {
                        if cursor.is_empty() {
                            break;
                        }
                        match decode(cursor) {
                            Ok((v, n)) => {
                                manual.push(Ok(v));
                                cursor = cursor.get(n..).unwrap_or_default();
                            }
                            Err(e) => {
                                manual.push(Err(e));
                                break; // iterator fuses on error
                            }
                        }
                    }
                    assert_eq!(
                        via_iter, manual,
                        "decode_iter disagreed with manual loop on {buf:02X?}"
                    );
                });
        }

        /// Once `decode_iter` yields an `Err`, every subsequent `next()`
        /// must be `None` (the iterator is fused).
        #[test]
        #[cfg_attr(miri, ignore)]
        fn decode_iter_fuses_after_any_error() {
            bolero::check!()
                .with_arbitrary::<Vec<u8>>()
                .for_each(|buf| {
                    let mut it = decode_iter(buf);
                    let mut seen_err = false;
                    for item in it.by_ref() {
                        assert!(
                            !seen_err,
                            "decode_iter yielded after an error on {buf:02X?}"
                        );
                        if item.is_err() {
                            seen_err = true;
                        }
                    }
                    if seen_err {
                        assert!(it.next().is_none(), "must stay fused");
                        assert!(it.next().is_none(), "must stay fused");
                    }
                });
        }
    }
}
