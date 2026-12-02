//@ milestone: M6
//@ expect: accept
// One guard held across a loop, then dropped before the next lock; a guard per iteration; a guard in a block
use std::sync::Mutex;
fn main() {
    let m = Mutex::new(Vec::new());
    let mut g = m.lock().unwrap();
    for i in 0..3 {
        g.push(i);
    }
    drop(g);
    for i in 3..5 {
        let mut g = m.lock().unwrap();
        g.push(i);
        if g.len() > 4 {
            break;
        }
    }
    let n = {
        let g = m.lock().unwrap();
        g.len()
    };
    println!("{n} {:?}", m.lock().unwrap());
}
