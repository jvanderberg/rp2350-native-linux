//@ rank: 2
//@ item: integer overflow panics (overflow checks on)
//@ src: Book 3.2
fn add(a: u8, b: u8) -> u8 {
    a + b
}
fn main() {
    println!("{}", add(200, 50));
    println!("{}", add(200, 56));
}
