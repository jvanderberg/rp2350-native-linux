//@ rank: 3
//@ item: Arc<Mutex<i32>> counter over 10 threads; Mutex's Debug
//@ src: Book 16.3 (listings 16-12, 16-15)
use std::sync::{Arc, Mutex};
use std::thread;
fn main() {
    let m = Mutex::new(5);
    {
        let mut num = m.lock().unwrap();
        *num = 6;
    }
    println!("m = {m:?}");
    let counter = Arc::new(Mutex::new(0));
    let mut handles = vec![];
    for _ in 0..10 {
        let counter = Arc::clone(&counter);
        let handle = thread::spawn(move || {
            let mut num = counter.lock().unwrap();
            *num += 1;
        });
        handles.push(handle);
    }
    for handle in handles {
        handle.join().unwrap();
    }
    println!("Result: {}", *counter.lock().unwrap());
    println!("strong {}", Arc::strong_count(&counter));
}
