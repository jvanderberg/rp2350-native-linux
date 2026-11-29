//@ rank: 2
//@ item: fs::write, fs::read_to_string
//@ src: Book 12.2
use std::fs;
fn main() {
    fs::write("out.txt", "hello\nfile\n").unwrap();
    let s = fs::read_to_string("out.txt").unwrap();
    println!("{:?} {}", s, s.lines().count());
    let b = fs::read("out.txt").unwrap();
    println!("{}", b.len());
    fs::remove_file("out.txt").unwrap();
    println!("{}", fs::read_to_string("out.txt").is_err());
}
