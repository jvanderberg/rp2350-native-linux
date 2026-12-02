// thread.c's spawn, join and drop with the atomics and a futex (G244):
// four threads add to one counter; a named thread with its own stack size
// prints; a dropped handle is reaped by the next spawn. The handoff line is
// the C side's futex wait/wake (std has no futex API).
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::Arc;

fn main() {
    let n = Arc::new(AtomicU32::new(0));
    let mut hs = Vec::new();
    for i in 0..4u32 {
        let n = n.clone();
        hs.push(std::thread::spawn(move || {
            for _ in 0..1000 {
                n.fetch_add(1, SeqCst);
            }
            i * 10
        }));
    }
    let mut sum = 0;
    for h in hs {
        sum += h.join().unwrap();
    }
    println!("{} {}", n.load(SeqCst), sum);
    let w = std::thread::Builder::new().name("worker".into()).stack_size(32 << 10).spawn(|| println!("in worker")).unwrap();
    w.join().unwrap();
    drop(std::thread::spawn(|| 5));
    println!("{}", std::thread::spawn(|| 6).join().unwrap());
    println!("handoff 7");
    println!("done");
}
