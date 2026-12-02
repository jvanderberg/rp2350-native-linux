//@ rank: 4
//@ item: OnceLock, RwLock readers and a writer, Barrier, thread names and ids
//@ src: std
use std::sync::{Arc, Barrier, OnceLock, RwLock};
use std::thread;
static CONFIG: OnceLock<String> = OnceLock::new();
fn main() {
    let c = CONFIG.get_or_init(|| String::from("cfg"));
    println!("{} {:?}", c, CONFIG.get());
    let lock = RwLock::new(5);
    {
        let r1 = lock.read().unwrap();
        let r2 = lock.read().unwrap();
        println!("{} {}", *r1, *r2);
    }
    *lock.write().unwrap() += 1;
    println!("{:?}", lock);
    let barrier = Arc::new(Barrier::new(3));
    let hs: Vec<_> = (0..3).map(|i| {
        let b = Arc::clone(&barrier);
        thread::Builder::new().name(format!("w{i}")).spawn(move || {
            b.wait();
            thread::current().name().unwrap().to_string()
        }).unwrap()
    }).collect();
    let names: Vec<String> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    println!("{:?} main={:?}", names, thread::current().name());
}
