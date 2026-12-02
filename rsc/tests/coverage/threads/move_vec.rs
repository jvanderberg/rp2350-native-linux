//@ rank: 2
//@ item: a move closure takes a Vec into the thread
//@ src: Book 16.1 (listing 16-5)
use std::thread;
fn main() {
    let v = vec![1, 2, 3];
    let handle = thread::spawn(move || {
        println!("Here's a vector: {v:?}");
        v.len()
    });
    println!("len {}", handle.join().unwrap());
}
