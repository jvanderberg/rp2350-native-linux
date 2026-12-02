//@ milestone: M6
//@ expect: accept
// Scoped threads borrow locals of the enclosing function: two readers, one writer of another value; the borrows end with the scope
use std::thread;
fn main() {
    let v = vec![1, 2, 3];
    let mut n = 0;
    let mut total = 0;
    thread::scope(|s| {
        s.spawn(|| println!("{:?}", v));
        s.spawn(|| println!("{}", v.len()));
        let h = s.spawn(|| {
            n += 1;
            n
        });
        total = h.join().unwrap();
    });
    n += 1;
    println!("{v:?} {n} {total}");
}
