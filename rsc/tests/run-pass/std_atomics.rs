//@ milestone: M6
//@ std-lite: oracle-only
// std::sync::atomic: a static counter across threads, and each
// operation's result on the integer and bool atomics.
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;

static HITS: AtomicUsize = AtomicUsize::new(0);
static READY: AtomicBool = AtomicBool::new(false);

fn main() {
    let hs: Vec<_> = (0..4)
        .map(|_| {
            thread::spawn(|| {
                for _ in 0..250 {
                    HITS.fetch_add(1, Ordering::Relaxed);
                }
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    println!("hits {}", HITS.load(Ordering::SeqCst));

    let flag = Arc::new(AtomicBool::new(false));
    let f2 = flag.clone();
    let t = thread::spawn(move || {
        while !READY.load(Ordering::Acquire) {
            thread::yield_now();
        }
        f2.store(true, Ordering::Release);
    });
    READY.store(true, Ordering::Release);
    t.join().unwrap();
    println!("flag {:?}", flag);

    let a = AtomicI32::new(5);
    println!("{} {}", a.fetch_sub(7, Ordering::SeqCst), a.load(Ordering::SeqCst));
    println!("{} {}", a.fetch_max(-10, Ordering::SeqCst), a.fetch_min(-10, Ordering::SeqCst));
    println!("{:?}", a.compare_exchange(-10, 3, Ordering::AcqRel, Ordering::Acquire));
    println!("{:?}", a.compare_exchange(-10, 4, Ordering::SeqCst, Ordering::Relaxed));
    println!("{} {:?}", a.swap(9, Ordering::SeqCst), a);
    println!("{:?}", a.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |x| if x < 10 { Some(x * 2) } else { None }));
    println!("{:?}", a.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |x| if x < 10 { Some(x * 2) } else { None }));

    // (250u8: G256)
    let b = AtomicU8::new(250u8);
    println!("{} {}", b.fetch_add(10, Ordering::SeqCst), b.load(Ordering::SeqCst));
    println!("{} {}", b.fetch_or(0x81, Ordering::SeqCst), b.fetch_and(0x0f, Ordering::SeqCst));
    println!("{} {}", b.fetch_xor(0xff, Ordering::SeqCst), b.fetch_nand(0x0f, Ordering::SeqCst));
    println!("{} {}", b.fetch_max(200, Ordering::SeqCst), b.into_inner());

    let c = AtomicBool::new(true);
    println!("{} {}", c.fetch_xor(true, Ordering::SeqCst), c.fetch_or(false, Ordering::SeqCst));
    let mut d = AtomicUsize::default();
    *d.get_mut() += 3;
    println!("{:?} {}", d, AtomicUsize::from(8).into_inner());
}
