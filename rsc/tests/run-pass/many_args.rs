//@ milestone: M2
fn five(a: i32, b: i32, c: i32, d: i32, e: i32) -> i32 {
    a - b * 2 + c * 3 - d * 4 + e * 5
}

fn eight(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32) -> i32 {
    five(a, b, c, d, e) * 10 + five(e, f, g, h, a)
}

fn twelve(a: u8, b: i8, c: u16, d: i16, e: u32, f: i32, g: bool, h: char, i: u8, j: i16, k: u32, l: i32) -> i64 {
    let mut s = a as i64 + b as i64 * 3 + c as i64 * 5 + d as i64 * 7 + e as i64 * 11 + f as i64 * 13;
    if g {
        s += h as i64;
    }
    s + i as i64 * 17 + j as i64 * 19 + k as i64 * 23 + l as i64 * 29
}

fn strs(a: &str, b: &str, c: &str, d: &str, e: &str) -> usize {
    a.len() * 10000 + b.len() * 1000 + c.len() * 100 + d.len() * 10 + e.len()
}

fn slices(a: &[i32], n: i32, b: &[i32], m: i32, c: &[i32]) -> i32 {
    a[a.len() - 1] * n + b[0] * m + c.len() as i32
}

fn main() {
    println!("{}", five(1, 2, 3, 4, 5));
    println!("{}", eight(1, 2, 3, 4, 5, 6, 7, 8));
    println!("{}", eight(-100, 200, -300, 400, -500, 600, -700, 800));
    println!("{}", twelve(255, -128, 65535, -32768, 4_000_000_000, -2_000_000_000, true, 'Z', 7, -7, 77, -77));
    println!("{}", twelve(0, 0, 0, 0, 0, 0, false, 'Z', 1, 1, 1, 1));
    println!("{}", strs("hello", "", "abc", "de", "fghij"));
    let x = [1, 2, 3];
    let y = [10, 20];
    println!("{}", slices(&x, 7, &y, 9, &x[1..]));
    let mut acc = 0;
    for i in 0..10 {
        acc = eight(acc % 1000, i, i * 2, i * 3, acc % 7, -i, i * i, 1);
    }
    println!("{}", acc);
}
