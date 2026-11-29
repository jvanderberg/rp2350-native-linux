//@ rank: 3
//@ item: std::num::Wrapping
//@ src: std
use std::num::Wrapping;
fn main() {
    let a = Wrapping(250u8);
    let b = Wrapping(10u8);
    println!("{} {}", (a + b).0, (b - a).0);
    let mut h = Wrapping(5381u32);
    for c in "hello".bytes() { h = h * Wrapping(33) + Wrapping(c as u32); }
    println!("{}", h);
}
