//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/borrowck-storage-dead.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn ok() {
    loop {
        let _x = 1;
    }
}

fn also_ok() {
    loop {
        let _x = String::new();
    }
}

fn fail() {
    loop {
        let x: i32;
        let _ = x + 1;
    }
}

fn main() {
    ok();
    also_ok();
    fail();
}
