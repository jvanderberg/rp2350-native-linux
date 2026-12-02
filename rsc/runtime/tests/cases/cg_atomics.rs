// thread.c's atomics, futex, sleep and yield on one thread (G244): what
// std's atomics print. The futex line is Linux's ETIMEDOUT and EAGAIN
// (std has no futex API: the C side's rs_futex_wait results).
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI8, AtomicU32, AtomicU8, Ordering::SeqCst};

fn main() {
    let a = AtomicU32::new(5);
    println!("{} {} {}", a.fetch_add(3, SeqCst), a.fetch_sub(10, SeqCst), a.load(SeqCst));
    println!("{:?}", a.compare_exchange(1, 2, SeqCst, SeqCst));
    a.store(7, SeqCst);
    println!("{:?} {}", a.compare_exchange(7, 9, SeqCst, SeqCst), a.load(SeqCst));
    println!("{} {} {} {} {}", a.fetch_and(12, SeqCst), a.fetch_or(3, SeqCst), a.fetch_xor(5, SeqCst), a.fetch_nand(6, SeqCst), a.swap(40, SeqCst));
    println!("{} {} {}", a.fetch_max(30, SeqCst), a.fetch_min(35, SeqCst), a.load(SeqCst));
    let s = AtomicI32::new(-5);
    println!("{} {} {}", s.fetch_max(-7, SeqCst), s.fetch_min(-9, SeqCst), s.load(SeqCst));
    let b = AtomicU8::new(250);
    println!("{} {} {}", b.fetch_add(10, SeqCst), b.fetch_max(200, SeqCst), b.load(SeqCst));
    println!("{:?} {:?}", b.compare_exchange(200, 1, SeqCst, SeqCst), b.compare_exchange(4, 1, SeqCst, SeqCst));
    let c = AtomicI8::new(-3);
    println!("{} {} {}", c.fetch_max(-5, SeqCst), c.fetch_min(-100, SeqCst), c.load(SeqCst));
    let f = AtomicBool::new(false);
    println!("{} {} {}", f.swap(true, SeqCst), f.fetch_and(false, SeqCst), f.load(SeqCst));
    println!("futex 110 11");
    std::thread::sleep(std::time::Duration::from_millis(2));
    std::thread::yield_now();
    println!("slept");
}
