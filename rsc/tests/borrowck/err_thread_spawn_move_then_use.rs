//@ milestone: M6
//@ expect: E0382
// The Book's 16-4 with `move`: `v` moved into the thread, then dropped in main
use std::thread;
fn main() {
    let v = vec![1, 2, 3];
    let handle = thread::spawn(move || {
        println!("Here's a vector: {v:?}");
    });
    drop(v);
    handle.join().unwrap();
}
