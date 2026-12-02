//@ milestone: M2
fn f(x: i64) -> (f64, f32) {
    (x as f64, x as f32)
}

fn g(x: u64) -> (f64, f32) {
    (x as f64, x as f32)
}

fn main() {
    let is = [0i64, 1, -1, i64::MAX, i64::MIN, 9007199254740993, -9007199254740993, 16777217, -16777217, 0x7fff_ffff, -0x8000_0000, 0x1_0000_0001];
    for i in 0..is.len() {
        let (a, b) = f(is[i]);
        println!("{} {:e} {:e}", is[i], a, b);
    }
    let us = [0u64, u64::MAX, 0x8000_0000_0000_0000, 0x8000_0000_0000_0401, 0xffff_ffff, 0x1_0000_0000, 18446744073709549568];
    for i in 0..us.len() {
        let (a, b) = g(us[i]);
        println!("{} {:e} {:e}", us[i], a, b);
    }
    let small = [i8::MIN as f64, i16::MIN as f64, u8::MAX as f64, u16::MAX as f64, u32::MAX as f64, i32::MIN as f64];
    for i in 0..small.len() {
        println!("{}", small[i]);
    }
    println!("{} {}", u32::MAX as f32, i32::MAX as f32);
    println!("{} {}", 16777217u32 as f32, 16777219i32 as f32);
    let mut acc: f64 = 0.0;
    for k in 0..100u64 {
        acc += (k * k * k) as f64;
    }
    println!("{}", acc);
}
