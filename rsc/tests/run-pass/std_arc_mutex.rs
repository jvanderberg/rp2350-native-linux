//@ milestone: M6
//@ std-lite: oracle-only
// Arc<Mutex<T>> across threads (Book 16.3), Arc's counts, try_unwrap and
// make_mut, Weak, and Mutex's try_lock, into_inner and Debug.
use std::sync::{Arc, Mutex, TryLockError, Weak};
use std::thread;

fn main() {
    let counter = Arc::new(Mutex::new(0));
    let mut handles = vec![];
    for _ in 0..10 {
        let counter = Arc::clone(&counter);
        let handle = thread::spawn(move || {
            for _ in 0..100 {
                let mut num = counter.lock().unwrap();
                *num += 1;
            }
        });
        handles.push(handle);
    }
    for handle in handles {
        handle.join().unwrap();
    }
    println!("Result: {}", *counter.lock().unwrap());
    println!("strong {} weak {}", Arc::strong_count(&counter), Arc::weak_count(&counter));

    let m = Mutex::new(vec![1, 2]);
    println!("{:?}", m);
    {
        let g = m.lock().unwrap();
        println!("{:?}", m);
        match m.try_lock() {
            Err(TryLockError::WouldBlock) => println!("would block"),
            _ => println!("locked twice"),
        }
        println!("{:?} {}", g, g.len());
    }
    m.lock().unwrap().push(3);
    println!("{} {:?}", m.is_poisoned(), m.into_inner().unwrap());

    let a = Arc::new(String::from("shared"));
    let w: Weak<String> = Arc::downgrade(&a);
    let b = a.clone();
    println!("{} {} {}", Arc::strong_count(&a), Arc::weak_count(&a), Arc::ptr_eq(&a, &b));
    let t = thread::spawn(move || format!("{}!", b));
    println!("{}", t.join().unwrap());
    println!("{:?}", w.upgrade());
    println!("{:?}", Arc::try_unwrap(a));
    println!("{:?}", w.upgrade());

    let mut x = Arc::new(5);
    let y = x.clone();
    *Arc::make_mut(&mut x) += 1;
    println!("{} {}", x, y);
    println!("{:?}", Arc::try_unwrap(y));

    let data = Arc::new(Mutex::new(Vec::new()));
    let hs: Vec<_> = (0..3)
        .map(|i| {
            let data = Arc::clone(&data);
            thread::spawn(move || data.lock().unwrap().push(i))
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    let mut v = data.lock().unwrap().clone();
    v.sort();
    println!("{:?}", v);
}
