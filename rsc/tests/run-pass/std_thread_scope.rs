//@ milestone: M6
//@ std-lite: oracle-only
// std::thread::scope: scoped threads borrow the caller's locals, a
// mutable borrow by one thread, join for a result, and the scope joining
// the rest at its end.
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;

fn main() {
    let mut v = vec![1, 2, 3];
    let mut x = 0;
    thread::scope(|s| {
        s.spawn(|| println!("hello from the first scoped thread: {:?}", v));
        s.spawn(|| {
            x += 1;
        });
    });
    let total = thread::scope(|s| {
        let h = s.spawn(|| v.iter().sum::<i32>());
        h.join().unwrap()
    });
    v.push(4);
    println!("{} {} {:?}", x, total, v);

    let count = AtomicUsize::new(0);
    let log = Mutex::new(Vec::new());
    let words = ["alpha", "beta", "gamma", "delta"];
    let n = thread::scope(|s| {
        for w in words.iter() {
            s.spawn(|| {
                count.fetch_add(w.len(), Ordering::SeqCst);
                log.lock().unwrap().push(*w);
            });
        }
        let named = thread::Builder::new()
            .name(String::from("scoped"))
            .spawn_scoped(s, || String::from(thread::current().name().unwrap()))
            .unwrap();
        named.join().unwrap()
    });
    let mut l = log.into_inner().unwrap();
    l.sort();
    println!("{} {} {:?}", n, count.load(Ordering::SeqCst), l);

    let mut chunks = vec![vec![3, 1, 2], vec![9, 7, 8]];
    thread::scope(|s| {
        for c in chunks.iter_mut() {
            s.spawn(move || c.sort());
        }
    });
    println!("{:?}", chunks);
}
