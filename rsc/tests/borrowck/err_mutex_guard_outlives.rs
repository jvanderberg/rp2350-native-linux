//@ milestone: M6
//@ expect: E0597
// A guard that outlives its mutex
use std::sync::Mutex;
fn main() {
    let g;
    {
        let m = Mutex::new(1);
        g = m.lock().unwrap();
    }
    println!("{}", *g);
}
