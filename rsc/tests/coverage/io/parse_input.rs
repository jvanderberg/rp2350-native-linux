//@ rank: 1
//@ item: parse whitespace-separated numbers from stdin
//@ src: std
use std::io::{self, Read};
fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let mut lines = input.lines();
    let n: usize = lines.next().unwrap().trim().parse().unwrap();
    let nums: Vec<i64> = lines.next().unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    assert_eq!(nums.len(), n);
    let grid: Vec<Vec<char>> = lines.map(|l| l.chars().collect()).collect();
    println!("{} {} {}", nums.iter().sum::<i64>(), nums.iter().max().unwrap(), grid.len());
}
