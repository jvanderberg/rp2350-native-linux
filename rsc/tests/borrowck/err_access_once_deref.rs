//@ milestone: M5
//@ expect: E0503
// `*r += 1` with `r` mutably borrowed: one error in rustc (the read's and
// the write's place and span are the same; no field with regions); see
// err_access_twice_region_field.
fn main() {
    let mut x = 1;
    let mut r = &mut x;
    let z = &mut r;
    *r += 1;
    drop(z);
}
