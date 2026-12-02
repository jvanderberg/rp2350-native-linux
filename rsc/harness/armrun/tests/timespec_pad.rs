// A time64 timespec is { i64 tv_sec; i32 tv_nsec; i32 pad } on 32-bit Arm;
// the kernel ignores the padding word. Each timed syscall here gets a
// 1 ms timeout with the padding set to non-zero garbage (1: a reader that
// takes 64-bit tv_nsec waits 4.3 s more; 0xdeadbeef: it waits for ever).
use std::arch::asm;
use std::time::Instant;

unsafe fn sys(n: u32, a: [u32; 6]) -> i32 {
    let r: i32;
    asm!("svc 0", in("r7") n, inlateout("r0") a[0] => r, in("r1") a[1], in("r2") a[2],
        in("r3") a[3], in("r4") a[4], in("r5") a[5], options(nostack));
    r
}

fn ts(pad: u32) -> [u32; 4] {
    [0, 0, 1_000_000, pad]
}

fn main() {
    let word: u32 = 7;
    for pad in [1u32, 0xdead_beef] {
        let t = ts(pad);
        let p = t.as_ptr() as u32;
        let w = &word as *const u32 as u32;
        let s = Instant::now();
        let r = unsafe { sys(422, [w, 0x80, 7, p, 0, 0]) }; // futex_time64 FUTEX_WAIT_PRIVATE
        println!("futex {pad:#x}: {r} {}", s.elapsed().as_millis() < 1000);
        let s = Instant::now();
        let r = unsafe { sys(407, [1, 0, p, 0, 0, 0]) }; // clock_nanosleep_time64 CLOCK_MONOTONIC
        println!("clock_nanosleep {pad:#x}: {r} {}", s.elapsed().as_millis() < 1000);
        let s = Instant::now();
        let r = unsafe { sys(414, [0, 0, p, 0, 8, 0]) }; // ppoll_time64, no fds
        println!("ppoll {pad:#x}: {r} {}", s.elapsed().as_millis() < 1000);
    }
    // tv_nsec out of range: EINVAL from each, as a negative return
    let bad = [0u32, 0, 2_000_000_000, 0];
    let p = bad.as_ptr() as u32;
    let w = &word as *const u32 as u32;
    let r = unsafe { [sys(422, [w, 0x80, 7, p, 0, 0]), sys(407, [1, 0, p, 0, 0, 0]), sys(414, [0, 0, p, 0, 8, 0])] };
    println!("invalid: {r:?}");
    // the same with a second thread alive (armrun's own timed waits)
    let h = std::thread::spawn(|| std::thread::sleep(std::time::Duration::from_millis(50)));
    let t = ts(0xdead_beef);
    let p = t.as_ptr() as u32;
    let w = &word as *const u32 as u32;
    let s = Instant::now();
    let r = unsafe { sys(422, [w, 0x80, 7, p, 0, 0]) };
    println!("threaded futex: {r} {}", s.elapsed().as_millis() < 1000);
    let s = Instant::now();
    let r = unsafe { sys(407, [1, 0, p, 0, 0, 0]) };
    println!("threaded clock_nanosleep: {r} {}", s.elapsed().as_millis() < 1000);
    h.join().unwrap();
}
