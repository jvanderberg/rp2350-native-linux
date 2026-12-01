//@ milestone: M6
// G179: long left-deep operator chains, typed and lowered in a loop (a
// recursion per term overflowed the board's stack at ~40).
fn sum(a: i64) -> i64 {
    a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a + a
}
fn mixed(x: u32) -> u32 {
    x + 8 - 1 + 9 - 2 + 10 - 3 + 11 - 4 + 12 - 5 + 13 - 6 + 1 - 7 + 2 - 8 + 3 - 9 + 4 - 10 + 5 - 11 + 6 - 12 + 7 - 0 + 8 - 1 + 9 - 2 + 10 - 3 + 11 - 4 + 12 - 5 + 13 - 6 + 1 - 7 + 2 - 8 + 3 - 9 + 4 - 10 + 5 - 11 + 6 - 12 + 7 - 0 + 8 - 1 + 9 - 2 + 10 - 3 + 11 - 4 + 12 - 5 + 13 - 6 + 1 - 7 + 2 - 8 + 3 - 9 + 4 - 10 + 5 - 11 + 6 - 12 + 7 - 0 + 8 ^ 0 | 0
}
fn shifts(x: u64, k: u32) -> u64 {
    x << (k + 0) | x >> 1 | x << (k + 2) | x >> 3 | x << (k + 4) | x >> 5 | x << (k + 1) | x >> 0 | x << (k + 3) | x >> 2 | x << (k + 0) | x >> 4 | x << (k + 2) | x >> 6 | x << (k + 4) | x >> 1 | x << (k + 1) | x >> 3 | x << (k + 3) | x >> 5 | x << (k + 0) | x >> 0 | x << (k + 2) | x >> 2 | x << (k + 4) | x >> 4 | x << (k + 1) | x >> 6 | x << (k + 3) | x >> 1 | x << (k + 0) | x >> 3 | x << (k + 2) | x >> 5 | x << (k + 4) | x >> 0 | x << (k + 1) | x >> 2 | x << (k + 3) | x >> 4
}
fn fl(x: f64) -> f64 {
    x * 0.5 + x * 1.5 + x * 2.5 + x * 3.5 + x * 4.5 + x * 5.5 + x * 6.5 + x * 7.5 + x * 8.5 + x * 9.5 + x * 10.5 + x * 11.5 + x * 12.5 + x * 13.5 + x * 14.5 + x * 15.5 + x * 16.5 + x * 17.5 + x * 18.5 + x * 19.5 + x * 20.5 + x * 21.5 + x * 22.5 + x * 23.5 + x * 24.5 + x * 25.5 + x * 26.5 + x * 27.5 + x * 28.5 + x * 29.5 + x * 30.5 + x * 31.5 + x * 32.5 + x * 33.5 + x * 34.5 + x * 35.5 + x * 36.5 + x * 37.5 + x * 38.5 + x * 39.5 + x * 40.5 + x * 41.5 + x * 42.5 + x * 43.5 + x * 44.5 + x * 45.5 + x * 46.5 + x * 47.5 + x * 48.5 + x * 49.5
}
fn bits(a: bool, b: bool) -> bool {
    a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a ^ a & b ^ (a | b) ^ !a
}
fn wrap(a: u8) -> u8 {
    a.wrapping_add(a) + a - a - a + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1
}
fn main() {
    println!("{} {}", sum(3), sum(-1));
    println!("{} {}", mixed(5), mixed(1000));
    println!("{:x}", shifts(0x81, 3));
    println!("{}", fl(2.0));
    println!("{} {}", bits(true, false), bits(false, false));
    println!("{}", wrap(7));
}
