// armrun test (G240): Mutex from 4 threads, Condvar, an mpsc channel
use std::sync::{Arc, Mutex, Condvar, mpsc};
use std::thread;
fn main() {
    let c = Arc::new(Mutex::new(0u64));
    let hs: Vec<_> = (0..4).map(|_| { let c = Arc::clone(&c); thread::spawn(move || for _ in 0..1000 { *c.lock().unwrap() += 1; }) }).collect();
    for h in hs { h.join().unwrap(); }
    println!("count {}", *c.lock().unwrap());
    let pair = Arc::new((Mutex::new(false), Condvar::new()));
    let p2 = Arc::clone(&pair);
    let h = thread::spawn(move || { let (m, cv) = &*p2; *m.lock().unwrap() = true; cv.notify_one(); });
    let (m, cv) = &*pair;
    let mut ready = m.lock().unwrap();
    while !*ready { ready = cv.wait(ready).unwrap(); }
    drop(ready);
    h.join().unwrap();
    let (tx, rx) = mpsc::channel();
    for i in 0..3 { let tx = tx.clone(); thread::spawn(move || tx.send(i * 7).unwrap()); }
    drop(tx);
    let mut got: Vec<i32> = rx.iter().collect();
    got.sort();
    println!("cond ok, got {:?}", got);
}
