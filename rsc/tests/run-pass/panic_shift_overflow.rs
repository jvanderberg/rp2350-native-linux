//@ milestone: M2
fn shl(a: u32, s: u32) -> u32 {
    a << s
}

fn main() {
    println!("{}", shl(1, 31));
    println!("{}", shl(1, 32));
}
