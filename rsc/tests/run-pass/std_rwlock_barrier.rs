//@ milestone: M6
//@ std-lite: oracle-only
// std::sync::RwLock (readers together, a writer alone, try_read and
// try_write, Debug) and Barrier (every thread passes together; one
// leader per generation).
use std::sync::{Arc, Barrier, Mutex, RwLock, TryLockError};
use std::thread;

fn main() {
    let lock = RwLock::new(5);
    {
        let r1 = lock.read().unwrap();
        let r2 = lock.read().unwrap();
        println!("{} {} {:?}", *r1, *r2, lock);
        match lock.try_write() {
            Err(TryLockError::WouldBlock) => println!("write would block"),
            _ => println!("?"),
        }
    }
    {
        let mut w = lock.write().unwrap();
        *w += 1;
        println!("{:?} {}", lock, lock.try_read().is_err());
    }
    println!("{:?} {}", lock, lock.is_poisoned());

    let data = Arc::new(RwLock::new(vec![1, 2, 3]));
    let mut hs = Vec::new();
    for i in 0..4 {
        let d = Arc::clone(&data);
        hs.push(thread::spawn(move || {
            if i % 2 == 0 {
                d.write().unwrap().push(i);
                0
            } else {
                d.read().unwrap().len()
            }
        }));
    }
    for h in hs {
        let n = h.join().unwrap();
        assert!(n == 0 || (3..=5).contains(&n));
    }
    let mut v = Arc::try_unwrap(data).unwrap().into_inner().unwrap();
    v.sort();
    println!("{:?}", v);

    let n = 5;
    let barrier = Arc::new(Barrier::new(n));
    let before = Arc::new(Mutex::new(0));
    let mut hs = Vec::new();
    for _ in 0..n {
        let b = Arc::clone(&barrier);
        let c = Arc::clone(&before);
        hs.push(thread::spawn(move || {
            *c.lock().unwrap() += 1;
            let r = b.wait();
            // everyone arrived before anyone left
            let seen = *c.lock().unwrap();
            let r2 = b.wait();
            (r.is_leader() as u32 + r2.is_leader() as u32, seen)
        }));
    }
    let mut leaders = 0;
    for h in hs {
        let (l, seen) = h.join().unwrap();
        leaders += l;
        assert_eq!(seen, n);
    }
    println!("leaders {} {:?}", leaders, barrier);
    let one = Barrier::new(1);
    println!("{:?}", one.wait());
}
