//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/match/guards-parenthesized-and.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let c = 1;
    let w = "T";
    match Some(5) {
        None if c == 1 && (w != "Y" && w != "E") => {}
        _ => panic!(),
    }
}
