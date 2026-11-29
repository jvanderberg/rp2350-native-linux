//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/mir/mir_codegen_call_converging.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn converging_fn() -> u64 {
    43
}

fn mir() -> u64 {
    let x;
    loop {
        x = converging_fn();
        break;
    }
    x
}

fn main() {
    assert_eq!(mir(), 43);
}
