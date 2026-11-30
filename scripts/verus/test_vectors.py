#!/usr/bin/env python3
"""Generate bijoux/src/u{32,64,128}/spec/tests.rs from specs/bijou{N}.md.

Every row of the specification's offset table, test vectors and error
test vectors becomes a proof obligation, so the model is checked against
the prose specification rather than against itself.

Usage: run scripts/verus/generate.sh from the repository root.
"""
import pathlib
import re


def section(md, start, stop):
    m = re.search(rf"^#+ {re.escape(start)}\s*$(.*?)^#+ {stop}", md, re.S | re.M)
    assert m, start
    return m.group(1)


def rows(text):
    out = []
    for line in text.splitlines():
        if not line.startswith("|") or set(line) <= set("|-: "):
            continue
        cells = [c.strip() for c in line.strip("|").split("|")]
        out.append(cells)
    return out[1:]  # drop header


def num(cell):
    cell = cell.replace(",", "").replace("^", "**").strip("`")
    return eval(cell, {"__builtins__": {}})


def hexbytes(cell):
    cell = cell.strip("`").strip()
    if cell.startswith("_"):
        return []
    return [int(b, 16) for b in cell.split()]


def seq(bs):
    return "seq![" + ", ".join(f"0x{b:02X}u8" for b in bs) + "]"


def lit(v):
    return f"{v:_}".replace(",", "_") if v < 10**6 else f"{v:,}".replace(",", "_")


for bits in (32, 64, 128):
    tiers = bits // 8
    md = pathlib.Path(f"specs/bijou{bits}.md").read_text()

    offsets = [num(r[2]) for r in rows(section(md, "Tag Byte", "Offset Table"))]
    assert len(offsets) == tiers + 1, offsets
    vectors = [(num(r[0]), hexbytes(r[1])) for r in rows(section(md, "Test Vectors", "Error Test Vectors"))]
    errors = [(hexbytes(r[0]), r[1]) for r in rows(section(md, "Error Test Vectors", r"[A-Z]"))]
    ex = re.search(r"Payload: `[\d,]+ − [\d,]+ = ([\d,]+)` → emit as 3-byte big-endian `([0-9A-Fx ]+)`", md)
    ex_val, ex_bytes = num(ex.group(1)), [int(b, 16) for b in ex.group(2).split()]

    lines = []
    w = lines.append
    w(f"""//! Concrete facts the model must agree with at {tiers} tiers, taken from the
//! [bijou{bits} specification][spec]: the offset table, the worked example,
//! and every encode, decode and error test vector.
//!
//! Generated from `specs/bijou{bits}.md`. These are proof fns with no
//! `ensures`. They pass when their assertions are provable. Their job is
//! to check that the model says what the specification says.
//!
//! The decode side is evaluated by Verus's interpreter (`by (compute)`).
//! The encode side follows from it: [`vector`] turns a successful decode
//! of a whole byte string into the statement that the string is the
//! encoding, using [`canonical`](crate::spec::properties::canonical).
//!
//! [spec]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou{bits}.md

use vstd::{{arithmetic::power::pow, prelude::*}};

use super::{{capacity_is_max, decode, encode, tiers}};
use crate::spec::{{
    model::{{DecodeOutcome, be_bytes, be_value, offset}},
    properties,
}};

verus! {{

/// If `s` decodes to `v` and consumes all of `s`, then `s` is the
/// encoding of `v`.
proof fn vector(v: u{bits}, s: Seq<u8>)
    requires
        decode(s) == DecodeOutcome::Ok(v as int, s.len()),
    ensures
        encode(v) =~= s,
{{
    capacity_is_max();
    properties::canonical(tiers(), s);
    assert(s.subrange(0, s.len() as int) =~= s);
}}

/// The offset table from § Tag Byte.
proof fn offsets_concrete() {{
    reveal(pow);""")
    for t, o in enumerate(offsets):
        w(f"    assert(offset(tiers(), {t}) == {lit(o)}) by (compute_only);")
    w(f"""}}

/// The worked example from § Encoding: a payload of {ex_val} in tier 3 is
/// `{' '.join(f'{b:02X}' for b in ex_bytes)}`.
proof fn worked_example() {{
    assert(be_bytes({ex_val}, 3) =~= {seq(ex_bytes)}) by (compute_only);
    assert(be_value({seq(ex_bytes)}) == {ex_val}) by (compute_only);
}}

/// § Test Vectors.
proof fn test_vectors() {{
    reveal(pow);""")
    for v, bs in vectors:
        w(f"    assert(decode({seq(bs)}) == DecodeOutcome::Ok({lit(v)}, {len(bs)})) by (compute_only);")
        w(f"    vector({lit(v)}, {seq(bs)});")
    w("""}

/// § Error Test Vectors.
proof fn error_vectors() {
    reveal(pow);""")
    for bs, err in errors:
        outcome = "TooShort" if "short" in err.lower() else "Overflow"
        w(f"    assert(decode({seq(bs)}) == DecodeOutcome::{outcome}) by (compute_only);")
    w("""}

} // verus!""")
    p = pathlib.Path(f"bijoux/src/u{bits}/spec/tests.rs")
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text("\n".join(lines) + "\n")
    print("wrote", p, len(vectors), "vectors", len(errors), "errors")
