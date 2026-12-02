//@ rank: 3
//@ item: several producers through cloned Senders, recv until all are dropped
//@ src: Book 16.2 (listing 16-11)
use std::sync::mpsc;
use std::thread;
fn main() {
    let (tx, rx) = mpsc::channel();
    for id in 0..3 {
        let tx = tx.clone();
        thread::spawn(move || {
            for j in 0..3 {
                tx.send(id * 10 + j).unwrap();
            }
        });
    }
    drop(tx);
    let mut got: Vec<i32> = Vec::new();
    for x in rx {
        got.push(x);
    }
    got.sort();
    println!("{:?}", got);
}
