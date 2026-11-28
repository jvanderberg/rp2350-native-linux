//@ milestone: M2
fn u8ops(a: u8, b: u8) {
    println!("u8 {} {}: {} {} {} {} {} {} {}", a, b, a / b, a % b, a & b, a | b, a ^ b, a >> 3, a < b);
}

fn i8ops(a: i8, b: i8) {
    println!("i8 {} {}: {} {} {} {} {}", a, b, a / b, a % b, a >> 2, a < b, !a);
}

fn u16ops(a: u16, b: u16) {
    println!("u16 {} {}: {} {} {} {} {}", a, b, max16(a, b), a / b, a % b, a >> 5, a <= b);
}

fn max16(a: u16, b: u16) -> u16 {
    if a > b { a } else { b }
}

fn i16ops(a: i16, b: i16) {
    println!("i16 {} {}: {} {} {} {}", a, b, a / b, a % b, a >> 15, a > b);
}

fn main() {
    u8ops(250, 7);
    u8ops(255, 255);
    u8ops(1, 200);
    i8ops(-128, 3);
    i8ops(127, -1);
    i8ops(-7, 2);
    u16ops(65535, 256);
    u16ops(1000, 1001);
    i16ops(-32768, 7);
    i16ops(32767, -32767);
    let mut s: u8 = 0;
    let mut t: i8 = -128;
    let mut u: u16 = 0;
    let mut v: i16 = 32767;
    for i in 0..100u8 {
        s = s % 200 + i / 2;
        t = (t / 2) + (i as i8 % 50);
        u = u % 60000 + i as u16 * 50;
        v = v / 3 - i as i16 * 100;
    }
    println!("{} {} {} {}", s, t, u, v);
    let a: u8 = 200;
    let b: u8 = 100;
    println!("{}", a as u16 + b as u16);
    println!("{}", (a as i32 - b as i32 * 3) as i8);
}
