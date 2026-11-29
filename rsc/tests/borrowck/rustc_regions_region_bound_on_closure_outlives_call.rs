//@ milestone: M5
//@ expect: E0505
// From rustc's tests/ui/regions/region-bound-on-closure-outlives-call.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn call_rec<F>(mut f: F) -> usize where F: FnMut(usize) -> usize {
    (|x| f(x))(call_rec(f))
}

fn main() {}
