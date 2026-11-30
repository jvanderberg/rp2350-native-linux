//@ rank: 2
//@ item: io::read_to_string(io::stdin()), stdin().read_to_string(&mut s)
//@ src: std
use std::io::{self, Read};
fn main() {
    let mut s = String::new();
    let n = io::stdin().read_to_string(&mut s).unwrap();
    println!("{n} {}", s.lines().count());
    let rest = io::read_to_string(io::stdin()).unwrap();
    println!("[{rest}]");
}
