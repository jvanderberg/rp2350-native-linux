//@ rank: 2
//@ item: `io::Error::new(kind, msg)` (a String and a &str) and `io::Error::other`, returned from an `io::Result` fn
//@ src: std::io::Error
use std::io::{self, ErrorKind};
fn check(n: i32) -> io::Result<i32> {
    if n < 0 { return Err(io::Error::new(ErrorKind::InvalidData, format!("negative: {}", n))); }
    if n == 0 { return Err(io::Error::new(ErrorKind::Other, "zero")); }
    if n > 9 { return Err(io::Error::other("big")); }
    Ok(n)
}
fn main() {
    for n in [-1, 0, 5, 10] {
        match check(n) { Ok(v) => println!("ok {}", v), Err(e) => println!("{:?}: {}", e.kind(), e) }
    }
}
