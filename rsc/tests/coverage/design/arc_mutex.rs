//@ rank: 3
//@ item: Arc<Mutex<T>>
//@ src: Book 16.3
//@ by-design: threads
use std::sync::{Arc, Mutex};
fn main() {
    let counter = Arc::new(Mutex::new(0));
    let c2 = Arc::clone(&counter);
    {
        let mut n = c2.lock().unwrap();
        *n += 1;
    }
    println!("Result: {}", *counter.lock().unwrap());
}
