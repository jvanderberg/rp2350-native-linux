//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/borrowck-ref-mut-of-imm.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn destructure(x: Option<isize>) -> isize {
    match x {
      None => 0,
      Some(ref mut v) => *v
    }
}

fn main() {
    assert_eq!(destructure(Some(22)), 22);
}
