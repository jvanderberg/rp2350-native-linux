//@ milestone: M6
//@ expect: accept
// The Book's 16-5: `move` gives the thread ownership of `v`; Arc clones moved into each thread
use std::sync::Arc;
use std::thread;
fn main() {
    let v = vec![1, 2, 3];
    let handle = thread::spawn(move || {
        println!("Here's a vector: {v:?}");
    });
    handle.join().unwrap();
    let a = Arc::new(String::from("shared"));
    let mut hs = Vec::new();
    for i in 0..3 {
        let a = Arc::clone(&a);
        hs.push(thread::spawn(move || a.len() + i));
    }
    for h in hs {
        println!("{}", h.join().unwrap());
    }
    println!("{a}");
}
