//@ milestone: M6
//@ expect: accept
// `&guard_temp[0]` in a let initializer: the guard temporary's lifetime is extended to the block, so the reference stays valid
use std::sync::Mutex;
fn main() {
    let m = Mutex::new(vec![1, 2]);
    let first = &m.lock().unwrap()[0];
    println!("{first}");
}
