//@ milestone: M2
fn main() {
    println!("{} {}", i8::MIN, i8::MAX);
    println!("{} {}", i16::MIN, i16::MAX);
    println!("{} {}", i32::MIN, i32::MAX);
    println!("{} {}", i64::MIN, i64::MAX);
    println!("{} {} {} {}", u8::MAX, u16::MAX, u32::MAX, u64::MAX);
    println!("{} {} {}", usize::MAX, isize::MIN, isize::MAX);
    let a: u8 = 250;
    let b: u16 = 65000;
    let c: u32 = 4_000_000_000;
    let d: u64 = 18_000_000_000_000_000_000;
    let e: i8 = -100;
    let f: i16 = -30000;
    let g: i64 = -9_000_000_000_000_000_000;
    println!("{} {} {} {} {} {} {}", a, b, c, d, e, f, g);
    let x = 7u8;
    let y = 300i16;
    let z = 0xffu32;
    let w = 0o777i64;
    let v = 0b1010_1010u8;
    println!("{} {} {} {} {}", x, y, z, w, v);
    let big: u64 = 1 << 40;
    println!("{}", big + 1);
    let n: usize = 3;
    let m: isize = -3;
    println!("{} {}", n * 7, m * 7);
}
