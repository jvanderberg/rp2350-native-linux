//@ milestone: M6
//@ std-lite: oracle-only
//@ run-args: one two three-and-more 4
// std-lite's env::args: the program's arguments, skipping argv[0], as an
// ExactSize and DoubleEnded iterator.
use std::env;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    println!("{:?}", args);
    println!("{}", env::args().len());
    let mut a = env::args();
    a.next();
    println!("{:?} {:?} {}", a.next_back(), a.next(), a.len());
    let back: Vec<String> = env::args().skip(1).rev().collect();
    println!("{:?}", back);
    let n: i32 = env::args().nth(4).unwrap().parse().unwrap();
    println!("{}", n * 10);
    for (i, s) in env::args().enumerate().skip(1) {
        print!("{}={} ", i, s.len());
    }
    println!();
}
