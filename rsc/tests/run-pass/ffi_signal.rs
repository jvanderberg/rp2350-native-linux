//@ milestone: M6
// G226/G231: an `extern "C" fn` handler from libc's signal(), run by a
// signal the program sends itself (raise, kill), with the program's
// registers back after it returns; SIG_IGN drops one (S's ffi_signal.rs).
static mut SEEN: i32 = 0;
static mut LAST: i32 = 0;

extern "C" fn on_signal(sig: i32) {
    unsafe {
        SEEN += 1;
        LAST = sig;
    }
}

extern "C" {
    fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    #[link_name = "signal"]
    fn signal_raw(sig: i32, handler: usize) -> usize;
    fn raise(sig: i32) -> i32;
    fn kill(pid: i32, sig: i32) -> i32;
    fn getpid() -> i32;
}

fn spin(n: u64) -> u64 {
    let mut a = 1u64;
    for i in 0..n {
        a = a.wrapping_mul(6364136223846793005).wrapping_add(i);
    }
    a
}

fn main() {
    unsafe {
        signal(10, on_signal); // SIGUSR1 on Linux
        let before = spin(100);
        let r = raise(10);
        let after = spin(100);
        println!("{} {} {} {}", r, SEEN, LAST, before == after);
        signal(12, on_signal); // SIGUSR2
        let k = kill(getpid(), 12);
        println!("{} {} {}", k, SEEN, LAST);
        let old = signal_raw(10, 1); // SIG_IGN
        raise(10);
        println!("{} {}", SEEN, old > 1);
        signal_raw(10, 0); // SIG_DFL
        raise(28); // SIGWINCH: ignored by default
        println!("{}", SEEN);
    }
}
