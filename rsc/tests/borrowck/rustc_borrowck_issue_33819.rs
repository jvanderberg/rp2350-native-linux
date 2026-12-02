//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/issue-33819.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let mut op = Some(2);
    match op {
        Some(ref v) => { let a = &mut v; },
        None => {},
    }
}
