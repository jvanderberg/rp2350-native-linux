//@ milestone: M2
fn main() {
    let mut x: u8 = 0;
    let mut i = 0;
    loop {
        x += 17;
        i += 1;
        println!("{} {}", i, x);
    }
}
