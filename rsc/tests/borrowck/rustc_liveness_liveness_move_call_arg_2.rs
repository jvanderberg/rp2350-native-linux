//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/liveness/liveness-move-call-arg-2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn take(_x: Box<isize>) {}


fn main() {
    let _ = || {
        let x: Box<isize> = Box::new(25);

        loop {
            take(x);
        }
    };
}
