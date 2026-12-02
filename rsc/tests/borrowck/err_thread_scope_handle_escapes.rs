//@ milestone: M6
//@ expect: reject
//@ known: borrowck: a closure's elided parameter lifetimes are fresh, so the scope closure may return a handle borrowing its &Scope (KNOWN.md)
// A ScopedJoinHandle returned out of the scope closure: the scope's lifetime escapes (rustc: lifetime may not live long enough, no code)
use std::thread;
fn main() {
    let v = vec![1];
    let h = thread::scope(|s| s.spawn(|| v.len()));
    let _ = h;
}
