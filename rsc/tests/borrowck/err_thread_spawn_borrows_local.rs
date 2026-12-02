//@ milestone: M6
//@ expect: E0373
// The Book's 16-3: thread::spawn's closure borrows `v`, but spawn needs F: 'static
use std::thread;
fn main() {
    let v = vec![1, 2, 3];
    let handle = thread::spawn(|| {
        println!("Here's a vector: {v:?}");
    });
    handle.join().unwrap();
}
