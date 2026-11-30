#!/usr/bin/env bash
# Regenerate the per-width Verus bridges and test vectors, then format them.
#
# The bridges in bijoux/src/{u,i}{32,64,128}/spec.rs and the test vectors
# in bijoux/src/u{32,64,128}/spec/tests.rs are generated: edit the
# templates here, not the outputs. Needs `verusfmt` (in the default dev
# shell). Run from the repository root.
set -euo pipefail

dir=$(dirname "$0")
python3 "$dir/unsigned_bridges.py"
python3 "$dir/signed_bridges.py"
python3 "$dir/test_vectors.py"

verusfmt bijoux/src/{u,i}{32,64,128}/spec.rs bijoux/src/u{32,64,128}/spec/tests.rs
# rustfmt owns everything outside `verus!` blocks, and CI checks it.
cargo fmt --all
