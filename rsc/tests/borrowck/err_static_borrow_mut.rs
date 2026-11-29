//@ milestone: M5
//@ expect: E0596
// A (non-`mut`) static is an immutable place.
static N: [u8; 2] = [1, 2];

fn main() {
    let r = &mut N;
    r[0] = 3;
}
