//@ rank: 2
//@ item: `fn main() -> io::Result<()>` with `?`, returning an Os error (stderr "Error: Os { .. }", exit 1)
//@ src: Book 9.3, std::io
use std::io::{self, Write};
fn main() -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "hello")?;
    out.flush()?;
    std::fs::read_to_string("/no/such/file")?;
    Ok(())
}
