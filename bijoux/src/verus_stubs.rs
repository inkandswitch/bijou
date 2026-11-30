//! Shims so Verus proof hints can live in production function bodies
//! when the `verus` feature is off.
//!
//! With the feature on, the real macros come from `vstd::prelude`.
//! Without it, these expand to nothing — the same result as Verus's own
//! ghost erasure, so compiled output is identical either way.

/// No-op stand-in for Verus's `proof!` block.
#[cfg(not(feature = "verus"))]
#[macro_export]
#[doc(hidden)]
macro_rules! proof {
    ($($tt:tt)*) => {};
}
