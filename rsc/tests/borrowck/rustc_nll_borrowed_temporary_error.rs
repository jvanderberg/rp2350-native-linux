//@ milestone: M5
//@ expect: E0716
// From rustc's tests/ui/nll/borrowed-temporary-error.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn gimme(x: &(u32,)) -> &u32 {
    &x.0
}

fn main() {
    let x = gimme({
        let v = 22;
        &(v,)
    });
    println!("{:?}", x);
}
