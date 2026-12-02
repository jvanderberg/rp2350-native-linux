//@ milestone: M6
//@ expect: accept
// One scoped thread per element, each with its own &mut; a Mutex shared by reference; results read after the scope
use std::sync::Mutex;
use std::thread;
fn main() {
    let mut v = vec![1, 2, 3];
    let sum = Mutex::new(0);
    thread::scope(|s| {
        for x in v.iter_mut() {
            let sum = &sum;
            s.spawn(move || {
                *x *= 10;
                *sum.lock().unwrap() += *x;
            });
        }
    });
    let n = sum.lock().unwrap().clone();
    println!("{v:?} {n} {}", sum.into_inner().unwrap());
}
