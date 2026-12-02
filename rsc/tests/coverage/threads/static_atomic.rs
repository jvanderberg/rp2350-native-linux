//@ rank: 3
//@ item: static AtomicUsize counter, fetch_add from threads; AtomicBool flag
//@ src: std
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
static COUNT: AtomicUsize = AtomicUsize::new(0);
static DONE: AtomicBool = AtomicBool::new(false);
fn main() {
    let hs: Vec<_> = (0..4).map(|_| thread::spawn(|| {
        for _ in 0..100 {
            COUNT.fetch_add(1, Ordering::Relaxed);
        }
    })).collect();
    for h in hs { h.join().unwrap(); }
    DONE.store(true, Ordering::SeqCst);
    println!("{} {}", COUNT.load(Ordering::SeqCst), DONE.load(Ordering::SeqCst));
    let a = AtomicUsize::new(5);
    println!("{:?} {:?}", a.compare_exchange(5, 7, Ordering::SeqCst, Ordering::SeqCst), a.compare_exchange(5, 9, Ordering::SeqCst, Ordering::SeqCst));
    println!("{:?}", a);
}
