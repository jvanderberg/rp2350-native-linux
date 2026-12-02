//@ milestone: M5
//@ expect: E0594
// From rustc's tests/ui/nll/issue-47388.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct FancyNum {
    num: u8,
}

fn main() {
    let mut fancy = FancyNum{ num: 5 };
    let fancy_ref = &(&mut fancy);
    fancy_ref.num = 6;
    println!("{}", fancy_ref.num);
}
