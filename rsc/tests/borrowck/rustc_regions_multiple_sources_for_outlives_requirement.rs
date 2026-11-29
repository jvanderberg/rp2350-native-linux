//@ milestone: M5
//@ expect: E0716
// From rustc's tests/ui/regions/multiple-sources-for-outlives-requirement.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn outlives_indir<'a: 'b, 'b, T: 'a>(_x: T) {}

fn foo<'b>() {
    outlives_indir::<'_, 'b, _>(&mut 1u32);
}

fn main() {}
