// armrun test (G240): a spin loop on an AtomicBool (the time slice), sleeping threads, park/unpark
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
fn main() {
    let flag = Arc::new(AtomicBool::new(false));
    let n = Arc::new(AtomicUsize::new(0));
    let (f2, n2) = (flag.clone(), n.clone());
    let h = thread::spawn(move || { while !f2.load(Ordering::Acquire) { n2.fetch_add(1, Ordering::Relaxed); } 42 });
    thread::sleep(std::time::Duration::from_millis(5));
    flag.store(true, Ordering::Release);
    println!("spin joined {} (spun: {})", h.join().unwrap(), n.load(Ordering::Relaxed) > 0);
    let t = std::time::Instant::now();
    let hs: Vec<_> = (0..3).map(|i| thread::spawn(move || { thread::sleep(std::time::Duration::from_millis(30)); i })).collect();
    let s: i32 = hs.into_iter().map(|h| h.join().unwrap()).sum();
    let ms = t.elapsed().as_millis();
    let _ = ms;
    println!("slept: {}", s);
    let main = thread::current();
    let h = thread::spawn(move || { main.unpark(); 1 });
    thread::park();
    println!("parked and unparked {}", h.join().unwrap());
}
