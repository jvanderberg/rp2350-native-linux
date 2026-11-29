//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/borrowck/borrowck-mut-vec-as-imm-slice.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn want_slice(v: &[isize]) -> isize {
    let mut sum = 0;
    for i in v { sum += *i; }
    sum
}

fn has_mut_vec(v: Vec<isize> ) -> isize {
    want_slice(&v)
}

pub fn main() {
    assert_eq!(has_mut_vec(vec![1, 2, 3]), 6);
}
