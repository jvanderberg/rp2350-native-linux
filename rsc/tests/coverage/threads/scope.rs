//@ rank: 3
//@ item: thread::scope borrowing locals (shared and mutable)
//@ src: std
use std::thread;
fn main() {
    let mut a = vec![1, 2, 3];
    let mut x = 0;
    thread::scope(|s| {
        s.spawn(|| {
            println!("hello from the first scoped thread {:?}", a);
        });
        s.spawn(|| {
            x += a[0] + a[2];
        });
    });
    a.push(4);
    let total = thread::scope(|s| {
        let h = s.spawn(|| a.iter().sum::<i32>());
        h.join().unwrap()
    });
    println!("{} {} {:?}", x, total, a);
}
