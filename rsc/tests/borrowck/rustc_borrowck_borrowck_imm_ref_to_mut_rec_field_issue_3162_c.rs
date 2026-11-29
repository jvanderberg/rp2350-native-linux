//@ milestone: M5
//@ expect: E0506
// From rustc's tests/ui/borrowck/borrowck-imm-ref-to-mut-rec-field-issue-3162-c.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let mut _a = 3;
    let b = &mut _a;
    {
        let c = &*b;
        _a = 4;
        drop(c);
    }
    drop(b);
}
