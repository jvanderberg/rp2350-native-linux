//@ milestone: M6
//@ std-lite: oracle-only
// std::sync::Condvar: the std docs' pair (wait in a loop, wait_while),
// wait_timeout and wait_timeout_while, notify_all to several waiters,
// and a bounded queue built from a Mutex and two Condvars.
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

fn main() {
    let pair = Arc::new((Mutex::new(false), Condvar::new()));
    let pair2 = Arc::clone(&pair);
    thread::spawn(move || {
        let (lock, cvar) = &*pair2;
        let mut started = lock.lock().unwrap();
        *started = true;
        cvar.notify_one();
    });
    let (lock, cvar) = &*pair;
    let mut started = lock.lock().unwrap();
    while !*started {
        started = cvar.wait(started).unwrap();
    }
    println!("started {}", *started);
    drop(started);

    let pair = Arc::new((Mutex::new(0u32), Condvar::new()));
    let mut hs = Vec::new();
    for _ in 0..3 {
        let p = Arc::clone(&pair);
        hs.push(thread::spawn(move || {
            let (m, c) = &*p;
            let g = c.wait_while(m.lock().unwrap(), |n| *n < 5).unwrap();
            *g
        }));
    }
    for _ in 0..5 {
        thread::sleep(Duration::from_millis(1));
        let (m, c) = &*pair;
        *m.lock().unwrap() += 1;
        c.notify_all();
    }
    let mut r = Vec::new();
    for h in hs {
        r.push(h.join().unwrap());
    }
    println!("{:?}", r);

    let m = Mutex::new(());
    let c = Condvar::new();
    let (g, res) = c.wait_timeout(m.lock().unwrap(), Duration::from_millis(3)).unwrap();
    println!("{:?} {}", res, res.timed_out());
    drop(g);
    // (a Condvar of its own: one used with two mutexes panics on macOS)
    let c = Condvar::new();
    let n = Mutex::new(1);
    let (g, res) = c.wait_timeout_while(n.lock().unwrap(), Duration::from_millis(2), |v| *v > 0).unwrap();
    println!("{} {}", *g, res.timed_out());
    drop(g);
    let (g, res) = c.wait_timeout_while(n.lock().unwrap(), Duration::from_millis(2), |v| *v > 5).unwrap();
    println!("{} {} {:?}", *g, res.timed_out(), c);
    drop(g);

    // a bounded queue: producers wait for room, the consumer for items
    let q = Arc::new((Mutex::new(VecDeque::new()), Condvar::new(), Condvar::new()));
    let qp = Arc::clone(&q);
    let prod = thread::spawn(move || {
        let (m, items, room) = &*qp;
        for i in 0..20 {
            let mut g = room.wait_while(m.lock().unwrap(), |d| d.len() >= 3).unwrap();
            g.push_back(i);
            items.notify_one();
        }
    });
    let (m, items, room) = &*q;
    let mut sum = 0;
    for _ in 0..20 {
        let mut g = items.wait_while(m.lock().unwrap(), |d| d.is_empty()).unwrap();
        let v = g.pop_front().unwrap();
        assert!(g.len() < 3);
        sum += v;
        room.notify_one();
    }
    prod.join().unwrap();
    println!("sum {}", sum);
}
