//@ rank: 2
//@ item: print! then io::stdout().flush()
//@ src: Book 2
use std::io::{self, Write};
fn main() {
    print!("Enter: ");
    io::stdout().flush().unwrap();
    let mut s = String::new();
    io::stdin().read_line(&mut s).unwrap();
    println!("got {}", s.trim());
}
