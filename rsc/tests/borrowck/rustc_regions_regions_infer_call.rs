//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-infer-call.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn takes_two(x: &isize, y: &isize) -> isize { *x + *y }

fn has_two<'a,'b>(x: &'a isize, y: &'b isize) -> isize {
    takes_two(x, y)
}

pub fn main() {
    assert_eq!(has_two(&20, &2), 22);
}
