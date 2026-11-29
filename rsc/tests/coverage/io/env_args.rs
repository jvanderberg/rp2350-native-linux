//@ rank: 2
//@ item: env::args().collect::<Vec<String>>(), args().nth(1), skip(1)
//@ src: Book 12.1
//@ run-args: first 22 third
use std::env;
fn main() {
    let args: Vec<String> = env::args().collect();
    println!("{} {:?}", args.len(), &args[1..]);
    let first = env::args().nth(1).unwrap_or_default();
    let n: i32 = env::args().skip(2).next().unwrap().parse().unwrap();
    println!("{first} {}", n * 2);
    for a in env::args().skip(1) { print!("<{a}>"); }
    println!();
}
