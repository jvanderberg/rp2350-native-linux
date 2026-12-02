//@ milestone: M2
fn main() {
    let a: i32 = 300;
    println!("{} {} {}", a as u8, a as i8, -1i32 as u8);
    println!("{} {}", -1i32 as u32, -1i8 as u64);
    println!("{} {}", 255u8 as i8, 65535u16 as i16);
    println!("{} {}", 4_000_000_000u32 as i32, -2i64 as u32);
    println!("{} {}", u64::MAX as u32, i64::MIN as i32);
    println!("{} {}", 'A' as u32, 97u8 as char);
    println!("{} {}", true as i32, false as u8);
    println!("{} {}", 3.99f64 as i32, -3.99f64 as i32);
    println!("{} {}", 1e10f64 as i32, -1e10f64 as i32);
    println!("{} {}", -5.5f64 as u8, 300.7f64 as u8);
    let nan = 0.0f64 / 0.0;
    println!("{} {}", nan as i32, nan as u64);
    println!("{} {}", 7i32 as f64 / 2.0, (7 / 2) as f64);
    println!("{}", 16777217i32 as f32);
    println!("{}", 123456789u64 as f64);
    println!("{}", 2.5f32 as f64);
    println!("{}", 0.1f64 as f32);
    let u: usize = 70000;
    println!("{} {}", u as u16, u as i64);
    let ch = 'é';
    println!("{}", ch as u32);
    let c2 = 0xe9u8 as char;
    println!("{}", c2);
}
