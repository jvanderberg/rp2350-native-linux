//@ milestone: M6
//@ std-lite: oracle-only
// std::sync::Once and OnceLock (a static initialized once by racing
// threads, set, get_or_init, take, Debug) and
// thread::park / park_timeout / Thread::unpark.
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Once, OnceLock};
use std::thread;
use std::time::Duration;

static INIT: Once = Once::new();
static RUNS: AtomicUsize = AtomicUsize::new(0);
static CONFIG: OnceLock<String> = OnceLock::new();

fn config() -> &'static str {
    CONFIG.get_or_init(|| {
        RUNS.fetch_add(1, Ordering::SeqCst);
        String::from("loaded")
    })
}

fn main() {
    let hs: Vec<_> = (0..4)
        .map(|_| {
            thread::spawn(|| {
                INIT.call_once(|| {
                    RUNS.fetch_add(1, Ordering::SeqCst);
                });
                config().len()
            })
        })
        .collect();
    for h in hs {
        assert_eq!(h.join().unwrap(), 6);
    }
    println!("{} {} {}", INIT.is_completed(), RUNS.load(Ordering::SeqCst), config());
    println!("{:?} {:?}", INIT, CONFIG);

    let cell: OnceLock<i32> = OnceLock::new();
    println!("{:?} {:?}", cell, cell.get());
    println!("{:?}", cell.set(1));
    println!("{:?}", cell.set(2));
    println!("{:?} {:?}", cell.get(), cell);
    let mut c3 = OnceLock::from(String::from("x"));
    println!("{:?} {:?} {:?}", c3.take(), c3.get(), c3.clone() == OnceLock::new());

    let once = Once::new();
    once.call_once_force(|st| println!("forced {}", st.is_poisoned()));
    once.call_once(|| println!("not run"));

    // park / unpark: the parked thread wakes for the flag
    let flag = Arc::new(AtomicBool::new(false));
    let f2 = Arc::clone(&flag);
    let parked = thread::spawn(move || {
        while !f2.load(Ordering::SeqCst) {
            thread::park();
        }
        "unparked"
    });
    thread::sleep(Duration::from_millis(2));
    flag.store(true, Ordering::SeqCst);
    parked.thread().unpark();
    println!("{}", parked.join().unwrap());

    // a token before park: park returns at once
    thread::current().unpark();
    thread::park();
    thread::park_timeout(Duration::from_millis(1));
    println!("main parked and back");
}
