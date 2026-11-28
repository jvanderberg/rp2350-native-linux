//@ milestone: M2
fn rem(a: u64, b: u64) -> u64 {
    a % b
}

fn main() {
    println!("{}", rem(u64::MAX, 0x1_0000_0000));
    println!("{}", rem(5, 0));
}
