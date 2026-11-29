//@ rank: 3
//@ item: mpsc::channel
//@ src: Book 16.2
//@ by-design: threads
use std::sync::mpsc;
use std::thread;
fn main() {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for i in 0..3 { tx.send(i).unwrap(); }
    });
    let got: Vec<i32> = rx.iter().collect();
    println!("{:?}", got);
}
