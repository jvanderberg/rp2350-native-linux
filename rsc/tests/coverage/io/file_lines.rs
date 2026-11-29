//@ rank: 3
//@ item: File::open + BufReader::new(f).lines()
//@ src: std
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
fn main() {
    fs::write("in.txt", "3\n4\n5\n").unwrap();
    let f = File::open("in.txt").expect("open");
    let reader = BufReader::new(f);
    let mut sum = 0;
    for line in reader.lines() {
        sum += line.unwrap().parse::<i32>().unwrap();
    }
    println!("{sum}");
}
