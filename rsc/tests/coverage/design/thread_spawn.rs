//@ rank: 2
//@ item: thread::spawn and join
//@ src: Book 16.1
//@ by-design: threads
use std::thread;
fn main() {
    let h = thread::spawn(|| 40 + 2);
    println!("{}", h.join().unwrap());
}
