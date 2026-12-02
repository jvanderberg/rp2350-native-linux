//@ milestone: M6
//@ expect: E0502
// A scoped thread mutates `v` while the scope body reads it
use std::thread;
fn main() {
    let mut v = vec![1];
    thread::scope(|s| {
        s.spawn(|| v.push(2));
        println!("{}", v.len());
    });
}
