//@ milestone: M5
//@ expect: E0597
// From rustc's tests/ui/nll/issue-52534-2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo(x: &u32) -> &u32 {
    let y;

    {
        let x = 32;
        y = &x
    }

    println!("{}", y);
    x
}

fn main() { }
