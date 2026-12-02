//@ milestone: M5
//@ expect: E0503,E0506
// `*t.0 += 1` with `t` mutably borrowed: the read and the write of the
// same place at one span are two errors in rustc when the place goes
// through a field of a type with regions (in its renumbered MIR each
// occurrence's field type has fresh regions, so its per-(place, span)
// dedup doesn't match them); see err_access_once_deref.
fn main() {
    let mut x = 1;
    let mut t = (&mut x,);
    let z = &mut t;
    *t.0 += 1;
    drop(z);
}
