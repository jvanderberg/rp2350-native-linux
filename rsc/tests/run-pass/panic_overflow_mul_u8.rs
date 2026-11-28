//@ milestone: M2
fn mul(a: u8, b: u8) -> u8 {
    a * b
}

fn main() {
    let mut x: u8 = 1;
    let mut i = 0;
    while i < 10 {
        x = mul(x, 3);
        println!("{}", x);
        i += 1;
    }
}
