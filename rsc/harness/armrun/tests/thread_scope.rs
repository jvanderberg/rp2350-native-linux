// armrun test (G240): thread::scope over split borrows
use std::thread;
fn main() {
    let mut data = vec![1, 2, 3, 4, 5, 6];
    let (a, b) = data.split_at_mut(3);
    thread::scope(|s| {
        s.spawn(|| for x in a.iter_mut() { *x *= 10 });
        s.spawn(|| for x in b.iter_mut() { *x += 1 });
    });
    let total = thread::scope(|s| { let h = s.spawn(|| data.iter().sum::<i32>()); h.join().unwrap() });
    println!("{:?} {}", data, total);
}
