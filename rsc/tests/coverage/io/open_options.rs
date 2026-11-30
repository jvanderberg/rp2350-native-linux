//@ rank: 3
//@ item: OpenOptions::new().append(true), fs::create_dir, read_dir
//@ src: std
use std::fs::{self, OpenOptions};
use std::io::Write;
fn main() {
    fs::write("log.txt", "one\n").unwrap();
    let mut f = OpenOptions::new().append(true).open("log.txt").unwrap();
    writeln!(f, "two").unwrap();
    drop(f);
    print!("{}", fs::read_to_string("log.txt").unwrap());
    fs::create_dir("sub").unwrap();
    fs::write("sub/a", "x").unwrap();
    let n = fs::read_dir("sub").unwrap().count();
    println!("{n}");
}
