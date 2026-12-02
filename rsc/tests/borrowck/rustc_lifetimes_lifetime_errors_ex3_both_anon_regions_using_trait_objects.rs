//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/lifetimes/lifetime-errors/ex3-both-anon-regions-using-trait-objects.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo(x:Box<dyn Fn(&u8, &u8)> , y: Vec<&u8>, z: &u8) {
  y.push(z);
}

fn main() { }
