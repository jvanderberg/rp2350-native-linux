//@ milestone: M6
//@ expect: E0502
// G239 (L's repro): println! borrows `q` for `{:?}` while a later argument, q.pop(), borrows it mutably
fn main() {
    let mut q = vec![1, 2, 3];
    println!("{:?} {:?} {:?}", q, q.pop(), q.pop());
}
