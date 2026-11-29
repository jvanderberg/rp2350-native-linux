//@ milestone: M6
// A VecDeque index past the end panics at the index (#[track_caller]).
use std::collections::VecDeque;
fn f(d: &VecDeque<u8>, i: usize) -> u8 {
    d[i]
}
fn main() {
    let mut d = VecDeque::new();
    d.push_front(1u8);
    d.push_back(2);
    println!("{}", f(&d, 1));
    println!("{}", f(&d, 2));
}
