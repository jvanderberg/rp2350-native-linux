//@ milestone: M6
//@ expect: E0505
// The mutex moved by into_inner while a guard across the loop still borrows it
use std::sync::Mutex;
fn main() {
    let m = Mutex::new(0);
    let mut g = m.lock().unwrap();
    for i in 0..3 {
        *g += i;
    }
    let v = m.into_inner().unwrap();
    *g += 1;
    println!("{v}");
}
