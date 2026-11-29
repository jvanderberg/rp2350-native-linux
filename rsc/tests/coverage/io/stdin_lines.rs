//@ rank: 1
//@ item: for line in io::stdin().lines()
//@ src: std
use std::io;
fn main() {
    let mut total = 0;
    for line in io::stdin().lines() {
        let line = line.unwrap();
        if line.is_empty() { continue; }
        total += line.len();
        println!("> {line}");
    }
    println!("{total}");
}
