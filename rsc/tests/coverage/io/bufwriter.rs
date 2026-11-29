//@ rank: 2
//@ item: BufWriter::new(stdout()) with writeln!
//@ src: std
use std::io::{self, BufWriter, Write};
fn main() {
    let stdout = io::stdout();
    let mut w = BufWriter::new(stdout.lock());
    for i in 0..5 {
        writeln!(w, "{i}").unwrap();
    }
    w.flush().unwrap();
}
