//@ milestone: M5
//@ expect: E0382,E0499,E0524
// From rustc's tests/ui/nll/closures-in-loops.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test messages where a closure capture conflicts with itself because it's in
// a loop.

fn repreated_move(x: String) {
    for i in 0..10 {
        || x;
    }
}

fn repreated_mut_borrow(mut x: String) {
    let mut v = Vec::new();
    for i in 0..10 {
        v.push(|| x = String::new());
    }
}

fn repreated_unique_borrow(x: &mut String) {
    let mut v = Vec::new();
    for i in 0..10 {
        v.push(|| *x = String::new());
    }
}

fn main() {}
