//@ rank: 4
//@ item: i128/u128 arithmetic and printing
//@ src: std
//@ by-design: 128-bit integers (out of scope; decided 2026-12-01)
fn main() {
    let a: i128 = 170141183460469231731687303715884105727;
    let b: u128 = 1 << 100;
    println!("{a}");
    println!("{b}");
    println!("{}", b / 3 + 7);
    let c: i128 = -12345678901234567890123;
    println!("{}", c * 3);
}
