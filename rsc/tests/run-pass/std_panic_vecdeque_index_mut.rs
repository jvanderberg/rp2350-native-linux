//@ milestone: M6
// A VecDeque IndexMut past the end panics at the index (#[track_caller]).
use std::collections::VecDeque;
fn set(d: &mut VecDeque<u8>, i: usize) {
    d[i] = 9;
}
fn main() {
    let mut d = VecDeque::new();
    d.push_back(1u8);
    set(&mut d, 0);
    println!("{:?}", d);
    set(&mut d, 1);
}
