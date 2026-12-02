// armrun test (G240): every thread waits forever: armrun reports a deadlock (exit 125)
use std::sync::mpsc;
use std::thread;
fn main() {
    let (tx, rx) = mpsc::channel::<i32>();
    let h = thread::spawn(move || rx.recv().unwrap());
    println!("about to deadlock");
    let r = h.join();
    drop(tx);
    println!("unreachable {:?}", r.is_ok());
}
