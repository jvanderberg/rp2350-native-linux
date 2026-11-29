//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/borrowck-mut-slice-of-imm-vec.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn write(v: &mut [isize]) {
    v[0] += 1;
}

fn main() {
    let v = vec![1, 2, 3];
    write(&mut v);
}
