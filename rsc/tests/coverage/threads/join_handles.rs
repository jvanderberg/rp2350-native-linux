//@ rank: 2
//@ item: spawn in a loop, join every handle, results in order
//@ src: Book 16.1
use std::thread;
use std::time::Duration;
fn main() {
    let mut handles = Vec::new();
    for i in 0..4 {
        handles.push(thread::spawn(move || {
            thread::sleep(Duration::from_millis(1));
            i * i
        }));
    }
    let squares: Vec<i32> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    println!("{:?}", squares);
}
