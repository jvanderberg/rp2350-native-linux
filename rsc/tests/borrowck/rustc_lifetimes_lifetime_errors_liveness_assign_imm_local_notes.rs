//@ milestone: M5
//@ expect: E0384
// From rustc's tests/ui/lifetimes/lifetime-errors/liveness-assign-imm-local-notes.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Check notes are placed on an assignment that can actually precede the current assignment
// Don't emit a first assignment for assignment in a loop.

fn test() {
    let x;
    if true {
        x = 1;
    } else {
        x = 2;
        x = 3;
    }
}

fn test_in_loop() {
    loop {
        let x;
        if true {
            x = 1;
        } else {
            x = 2;
            x = 3;
        }
    }
}

fn test_using_loop() {
    let x;
    loop {
        if true {
            x = 1;
        } else {
            x = 2;
        }
    }
}

fn main() {}
