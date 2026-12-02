//@ milestone: M6
//@ expect: E0502
//@ known: borrowck: rsc borrows a format argument at its piece, not when it is evaluated, so a later argument's code may take it mutably (G239, deferred)
// G239 (L's repro): println! borrows `q` for `{:?}` while a later argument, q.pop(), borrows it mutably
fn main() {
    let mut q = vec![1, 2, 3];
    println!("{:?} {:?} {:?}", q, q.pop(), q.pop());
}
