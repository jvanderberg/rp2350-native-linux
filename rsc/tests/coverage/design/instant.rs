//@ rank: 3
//@ item: std::time::Instant::now(), Duration
//@ src: std
//@ by-design: clocks (std::time)
use std::time::{Duration, Instant};
fn main() {
    let start = Instant::now();
    let mut x = 0u64;
    for i in 0..1000 { x += i; }
    let el = start.elapsed();
    println!("{x} {}", el < Duration::from_secs(60));
    println!("{:?}", Duration::from_millis(1500));
}
