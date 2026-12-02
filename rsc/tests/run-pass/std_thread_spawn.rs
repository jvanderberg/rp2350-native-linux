//@ milestone: M6
//@ std-lite: oracle-only
// std::thread: spawn and join (Book 16.1), Builder's name and stack
// size, current() inside and outside a thread, ThreadId, and the
// handles' Debug.
use std::thread;
use std::time::Duration;

fn main() {
    let h = thread::spawn(|| 40 + 2);
    println!("{}", h.join().unwrap());

    let v = vec![1, 2, 3];
    let h = thread::spawn(move || {
        thread::sleep(Duration::from_millis(1));
        println!("Here's a vector: {:?}", v);
        v.len()
    });
    println!("{:?}", h);
    println!("len {}", h.join().unwrap());

    let main = thread::current();
    println!("{:?} {:?}", main.name(), main.id());
    println!("{:?}", main);

    let b = thread::Builder::new().name(String::from("worker")).stack_size(32 * 1024);
    let h = b
        .spawn(|| {
            let me = thread::current();
            (String::from(me.name().unwrap()), me.id())
        })
        .unwrap();
    let id = h.thread().id();
    println!("{:?}", h.thread());
    let (name, inner) = h.join().unwrap();
    println!("{} {:?} {}", name, inner, inner == id);
    println!("{}", inner != main.id());

    let unnamed = thread::spawn(|| thread::current().name().is_none());
    println!("unnamed {}", unnamed.join().unwrap());

    let mut hs = Vec::new();
    for i in 0..4u32 {
        hs.push(thread::spawn(move || {
            thread::yield_now();
            i * i
        }));
    }
    let mut sum = 0;
    for h in hs {
        sum += h.join().unwrap();
    }
    println!("sum {}", sum);

    // a dropped handle: the thread runs on, detached
    let d = thread::spawn(|| 7);
    drop(d);
    thread::sleep(Duration::from_millis(5));
    println!("done");
}
