//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/moves/borrow-closures-instead-of-move.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn takes_fn(f: impl Fn()) {
    loop {
        takes_fnonce(f);
    }
}

fn takes_fn_mut(m: impl FnMut()) {
    if maybe() {
        takes_fnonce(m);
    }
    takes_fnonce(m);
}

fn has_closure() {
    let mut x = 0;
    let mut closure = || {
        x += 1;
    };
    takes_fnonce(closure);
    closure();
}

fn maybe() -> bool {
    false
}

// Could also be Fn[Mut], here it doesn't matter
fn takes_fnonce(_: impl FnOnce()) {}

fn main() {}
