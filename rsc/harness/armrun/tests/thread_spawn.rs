// armrun test (G240): spawn and join, a returned value, Builder's name, a child's panic
use std::thread;
fn main() {
    let v = vec![1, 2, 3];
    let h = thread::spawn(move || { let s: i32 = v.iter().sum(); println!("child sum {}", s); s * 2 });
    let r = h.join().unwrap();
    let hs: Vec<_> = (0..4).map(|i| thread::spawn(move || i * i)).collect();
    let sq: Vec<i32> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    let name = thread::Builder::new().name("worker".into()).spawn(|| thread::current().name().unwrap().to_string()).unwrap().join().unwrap();
    println!("{} {:?} {}", r, sq, name);
    let p = thread::spawn(|| panic!("boom")).join();
    println!("child panicked: {}", p.is_err());
}
