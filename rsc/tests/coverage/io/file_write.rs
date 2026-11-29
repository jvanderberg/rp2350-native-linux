//@ rank: 3
//@ item: File::create + write!/write_all
//@ src: std
use std::fs::{self, File};
use std::io::Write;
fn main() -> std::io::Result<()> {
    let mut f = File::create("w.txt")?;
    write!(f, "a={}", 1)?;
    writeln!(f, ", b={}", 2)?;
    f.write_all(b"raw bytes\n")?;
    drop(f);
    print!("{}", fs::read_to_string("w.txt")?);
    Ok(())
}
