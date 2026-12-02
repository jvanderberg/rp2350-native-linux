// A panic in a spawned thread (G244): its header names the thread, and
// rsc ends the process with 101 (no unwinding); here main does the same
// after join returns the Err rustc gives it.
fn main() {
    println!("start");
    let h = std::thread::Builder::new().name("worker".into()).spawn(|| {
        panic!("boom");
    });
    let _ = h.unwrap().join();
    std::process::exit(101);
}
