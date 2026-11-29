//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/let-else/let-else-irrefutable.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let x = 1 else { return };

    // Multiline else blocks should not get printed
    let x = 1 else {
        eprintln!("problem case encountered");
        return
    };

    let case = Some("a");
    let name = Some(case) else {
        eprintln!("problem case encountered");
        return
    };
}
