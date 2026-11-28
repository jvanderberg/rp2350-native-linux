//@ milestone: M2
fn fib(n: u32) -> u64 {
    if n < 2 { n as u64 } else { fib(n - 1) + fib(n - 2) }
}

fn fib_pair(n: u32) -> (u64, u64) {
    if n == 0 {
        return (0, 1);
    }
    let (a, b) = fib_pair(n / 2);
    let c = a * (2 * b - a);
    let d = a * a + b * b;
    if n % 2 == 0 { (c, d) } else { (d, c + d) }
}

fn egcd(a: i64, b: i64) -> (i64, i64, i64) {
    if b == 0 {
        (a, 1, 0)
    } else {
        let (g, x, y) = egcd(b, a % b);
        (g, y, x - (a / b) * y)
    }
}

fn pow_mod(b: u64, e: u64, m: u64) -> u64 {
    if e == 0 {
        1 % m
    } else if e % 2 == 0 {
        let h = pow_mod(b, e / 2, m);
        h * h % m
    } else {
        b % m * pow_mod(b, e - 1, m) % m
    }
}

fn depth(n: u32) -> u32 {
    if n == 0 { 0 } else { 1 + depth(n - 1) }
}

fn partitions(n: i32, max: i32) -> u64 {
    if n == 0 {
        return 1;
    }
    let mut s = 0;
    let mut k = if max < n { max } else { n };
    while k >= 1 {
        s += partitions(n - k, k);
        k -= 1;
    }
    s
}

fn main() {
    println!("{}", fib(25));
    let ns = [10u32, 50, 80, 90];
    for i in 0..ns.len() {
        let (a, b) = fib_pair(ns[i]);
        println!("{} {} {}", ns[i], a, b);
    }
    let (g, x, y) = egcd(240, 46);
    println!("{} {} {}", g, x, y);
    let (g, x, y) = egcd(1_000_000_007, 998_244_353);
    println!("{} {} {}", g, x, y);
    println!("{}", pow_mod(2, 1_000_000, 1_000_000_007));
    println!("{}", pow_mod(123_456_789, 987_654_321, 4_294_967_291));
    println!("{}", depth(1000));
    println!("{}", partitions(40, 40));
}
