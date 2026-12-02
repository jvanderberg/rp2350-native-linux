//@ milestone: M2
fn fib(n: u32) -> u64 {
    let mut a: u64 = 0;
    let mut b: u64 = 1;
    for _ in 0..n {
        let t = a + b;
        a = b;
        b = t;
    }
    a
}

fn main() {
    println!("{}", fib(90));
    let x: u64 = 12345678901234567;
    let y: u64 = 987654321;
    println!("{} {} {}", x / y, x % y, x - y * 3);
    println!("{}", y * y);
    let p: i64 = -123456789012;
    let q: i64 = 1000;
    println!("{} {}", p / q, p % q);
    println!("{} {}", p / -q, p % -q);
    let mut h: u64 = 7;
    let s = "hash me";
    let bs = s.as_bytes();
    for i in 0..bs.len() {
        h = (h * 1_000_003 + bs[i] as u64) % 1_000_000_000_039;
    }
    println!("{}", h);
    let m: i64 = i64::MAX / 3;
    println!("{}", m * 2 + 1);
    let k: u32 = 3_000_000_000;
    println!("{}", k as u64 * 2);
}
