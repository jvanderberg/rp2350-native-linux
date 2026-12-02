//@ milestone: M6
//@ expect: E0499
// Two scoped threads that both mutate `n`
use std::thread;
fn main() {
    let mut n = 0;
    thread::scope(|s| {
        s.spawn(|| n += 1);
        s.spawn(|| n += 1);
    });
    println!("{n}");
}
