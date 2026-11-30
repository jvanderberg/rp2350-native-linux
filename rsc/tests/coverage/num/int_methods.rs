//@ rank: 1
//@ item: abs, pow, min, max, signum
//@ src: std
fn main() {
    let a: i32 = -7;
    println!("{} {} {}", a.abs(), 2i32.pow(10), 3u64.pow(20));
    println!("{} {} {}", a.signum(), 0i32.signum(), 5.min(3));
    println!("{} {}", 5.max(9), (-2i64).abs());
    let v: u32 = 10;
    println!("{} {}", v.min(4), u8::MAX.max(1));
}
