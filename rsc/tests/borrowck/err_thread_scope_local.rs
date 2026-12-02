//@ milestone: M6
//@ expect: E0373
// A scoped thread borrowing a local of the scope closure: it may outlive that closure
use std::thread;
fn main() {
    thread::scope(|s| {
        let local = vec![1];
        s.spawn(|| println!("{:?}", local));
    });
}
