//@ milestone: M2
fn add(a: u64, b: u64) -> u64 {
    a + b
}

fn main() {
    println!("{}", add(u64::MAX - 5, 5));
    println!("{}", add(0xffff_ffff, 1));
    println!("{}", add(u64::MAX, 1));
}
