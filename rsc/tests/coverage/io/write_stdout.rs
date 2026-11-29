//@ rank: 2
//@ item: writeln!(io::stdout(), ..), stdout().lock()
//@ src: std
use std::io::{self, Write};
fn main() {
    let mut out = io::stdout();
    writeln!(out, "line {}", 1).unwrap();
    let mut lock = io::stdout().lock();
    write!(lock, "a").unwrap();
    writeln!(lock, "b").unwrap();
    lock.write_all(b"raw\n").unwrap();
    writeln!(io::stderr(), "err").unwrap();
}
