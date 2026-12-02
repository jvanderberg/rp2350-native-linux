//@ milestone: M6
//@ expect: accept
// The Book's 16-15: `*m.lock().unwrap() += 1`, whose guard is a temporary dropped at the end of the statement, so the next lock and `into_inner` are fine
use std::sync::{Arc, Mutex};
use std::thread;
fn main() {
    let m = Mutex::new(0);
    *m.lock().unwrap() += 1;
    *m.lock().unwrap() += 1;
    let x = *m.lock().unwrap();
    println!("{x} {:?}", m.lock().unwrap());
    let counter = Arc::new(Mutex::new(0));
    let mut handles = vec![];
    for _ in 0..4 {
        let counter = Arc::clone(&counter);
        handles.push(thread::spawn(move || {
            let mut num = counter.lock().unwrap();
            *num += 1;
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    println!("Result: {}", *counter.lock().unwrap());
    println!("{}", m.into_inner().unwrap());
}
