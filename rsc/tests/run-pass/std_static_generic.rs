//@ milestone: M6
//@ std-lite: oracle-only
// std's statics named from generic std fns that this crate instantiates
// (thread::spawn's, Builder's, for closures of their own types): one copy
// of each, std's, shared with std's own code: the ids count up from
// main's, across threads spawned from different generic instances
use std::thread;

fn spawn_id<T: Send + 'static>(v: T) -> (thread::ThreadId, T) {
    thread::spawn(move || (thread::current().id(), v)).join().unwrap()
}

fn main() {
    let main_id = thread::current().id();
    let (a, x) = spawn_id(7u8);
    let (b, s) = spawn_id(String::from("s"));
    let c = thread::Builder::new()
        .name(String::from("named"))
        .spawn(|| {
            let t = thread::current();
            (t.id(), String::from(t.name().unwrap()))
        })
        .unwrap()
        .join()
        .unwrap();
    println!("{:?} {:?} {:?} {:?}", main_id, a, b, c.0);
    println!("{} {} {}", x, s, c.1);
    println!("{} {}", a != b, b != c.0);
}
