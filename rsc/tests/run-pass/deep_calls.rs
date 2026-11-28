//@ milestone: M2
fn f0(a: i64, b: i32, c: i32, d: i32, e: i32) -> i64 { a + b as i64 - c as i64 + d as i64 - e as i64 }
fn f1(a: i64, b: i32, c: i32, d: i32, e: i32) -> i64 { f0(a * 3, c, b, e, d) + 1 }
fn f2(a: i64, b: i32, c: i32, d: i32, e: i32) -> i64 { f1(a - 7, b + 1, c, d - 1, e) * 2 }
fn f3(a: i64, b: i32, c: i32, d: i32, e: i32) -> i64 { f2(a, e, d, c, b) - a }
fn f4(a: i64, b: i32, c: i32, d: i32, e: i32) -> i64 { f3(a + 11, b * 2, c * 3, d, e) ^ 5 }
fn f5(a: i64, b: i32, c: i32, d: i32, e: i32) -> i64 { f4(a, b, c, d, e) + f3(a, e, d, c, b) }
fn f6(a: i64, b: i32, c: i32, d: i32, e: i32) -> i64 { f5(a / 2, b - 3, c, d + 3, e) % 1_000_000_007 }
fn f7(a: i64, b: i32, c: i32, d: i32, e: i32) -> i64 { f6(a * a % 1_000_003, c, d, e, b) }
fn f8(a: i64, b: i32, c: i32, d: i32, e: i32) -> i64 { f7(a + b as i64, b, c, d, e) - f6(a, 1, 2, 3, 4) }
fn f9(a: i64, b: i32, c: i32, d: i32, e: i32) -> i64 { f8(a, b, c, d, e) + f8(-a, e, d, c, b) }

fn sum_to(n: u32, acc: u64) -> u64 {
    if n == 0 { acc } else { sum_to(n - 1, acc + n as u64) }
}

fn main() {
    for i in 0..8 {
        println!("{}", f9(i * 1_000_000_000, i as i32, -(i as i32), 3, 4));
    }
    println!("{}", sum_to(1000, 0));
}
