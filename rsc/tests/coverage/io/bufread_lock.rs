//@ rank: 2
//@ item: stdin().lock().lines() and BufRead
//@ src: std
use std::io::{self, BufRead};
fn main() {
    let stdin = io::stdin();
    let mut words = 0;
    for line in stdin.lock().lines() {
        let line = line.expect("read");
        words += line.split_whitespace().count();
    }
    println!("{words}");
}
