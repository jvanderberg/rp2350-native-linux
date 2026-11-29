//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/moves/move-in-guard-1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {


    let x: Box<_> = Box::new(1);

    let v = (1, 2);

    match v {
        (1, _) if take(x) => (),
        (_, 2) if take(x) => (),
        _ => (),
    }
}

fn take<T>(_: T) -> bool { false }
