//@ milestone: M2
fn shl(x: u64, n: u32) -> u64 {
    x << n
}

fn main() {
    println!("{}", shl(1, 63));
    println!("{}", shl(1, 64));
}
