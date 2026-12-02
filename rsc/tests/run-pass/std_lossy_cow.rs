//@ milestone: M6
//@ std-lite: oracle-only
// G253 (pulse-rs port): String::from_utf8_lossy is a Cow<str>: into_owned,
// and Borrowed for UTF-8, Owned otherwise.
// pulse-rs: a C char array turned into a String.
use std::borrow::Cow;
fn main() {
    let b = b"rp2350\0\0\0";
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    let s: String = String::from_utf8_lossy(&b[..n]).into_owned();
    println!("{}", s);
    match String::from_utf8_lossy(b"a\xffb") {
        Cow::Borrowed(x) => println!("borrowed {}", x),
        Cow::Owned(x) => println!("owned {}", x),
    }
}
