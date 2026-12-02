//@ milestone: M2
fn mul(a: u64, b: u64) -> u64 {
    a * b
}

fn imul(a: i64, b: i64) -> i64 {
    a * b
}

fn main() {
    println!("{}", mul(0xffff_ffff, 0xffff_ffff));
    println!("{}", mul(0x1_0000_0000, 0xffff_ffff));
    println!("{}", mul(123_456_789, 987_654_321));
    println!("{}", mul(4_294_967_296, 4_294_967_295));
    println!("{}", mul(u64::MAX, 1));
    println!("{}", mul(u64::MAX / 3, 3));
    println!("{}", mul(0, u64::MAX));
    println!("{}", imul(-1, i64::MAX));
    println!("{}", imul(i64::MIN, 1));
    println!("{}", imul(-3_037_000_499, 3_037_000_499));
    println!("{}", imul(-4_294_967_296, -2_147_483_647));
    println!("{}", imul(-7, -8));
    let mut p: u64 = 1;
    for i in 1..21u64 {
        p *= i;
        println!("{}! = {}", i, p);
    }
    let mut q: i64 = 1;
    for _ in 0..62 {
        q *= -2;
        q /= -2;
        q *= 2;
    }
    println!("{}", q);
}
