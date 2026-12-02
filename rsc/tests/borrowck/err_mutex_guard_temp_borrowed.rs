//@ milestone: M6
//@ expect: E0716
// A method call on a guard temporary returns a reference into it; the guard drops at the end of the statement but the reference is used later
use std::sync::Mutex;
fn main() {
    let m = Mutex::new(vec![1, 2]);
    let first = m.lock().unwrap().first();
    println!("{first:?}");
}
