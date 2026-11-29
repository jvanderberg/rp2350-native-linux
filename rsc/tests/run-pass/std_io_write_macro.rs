//@ milestone: M6
//@ std-lite: oracle-only
// write! and writeln! into an io::Write (contract 3.5.3, through
// FmtAdapter): Vec<u8>, stdout and its lock, a BufWriter, a File, `&mut W`,
// a writer that fails (the io error is the result) and one that stops
// (write_all's WriteZero).
use std::fs::{self, File};
use std::io::{self, BufWriter, Error, ErrorKind, Write};

struct Fails;

impl Write for Fails {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        // (imported: `io::Error::from` by path is a gap sent to the coordinator)
        Err(Error::from(ErrorKind::BrokenPipe))
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Stops {
    left: usize,
}

impl Write for Stops {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = if b.len() < self.left { b.len() } else { self.left };
        self.left -= n;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn emit<W: Write>(w: &mut W, n: i32) -> io::Result<()> {
    write!(w, "n={} ", n)?;
    writeln!(w, "{:>4}|{:<3}|{:?}", n * 2, "ab", Some(n))
}

fn main() -> io::Result<()> {
    let mut v: Vec<u8> = Vec::new();
    write!(v, "{}-{}", 1, "two")?;
    writeln!(v)?;
    writeln!(&mut v, "{:03}", 7)?;
    emit(&mut v, 5)?;
    println!("{:?}", io::read_to_string(v.as_slice())?);
    let out = io::stdout();
    write!(out.lock(), "lock {} ", 1)?;
    writeln!(io::stdout(), "stdout {}", 2)?;
    {
        let mut w = BufWriter::new(io::stdout());
        for i in 0..3 {
            write!(w, "[{}]", i)?;
        }
        writeln!(w)?;
    }
    writeln!(io::stderr(), "to stderr {}", 3)?;
    {
        let mut f = File::create("w.txt")?;
        writeln!(f, "line {}", 1)?;
        emit(&mut f, 9)?;
    }
    print!("{}", fs::read_to_string("w.txt")?);
    match write!(Fails, "x{}", 1) {
        Ok(()) => println!("ok"),
        Err(e) => println!("err {:?} {}", e.kind(), e),
    }
    let mut s = Stops { left: 4 };
    match writeln!(s, "{} {}", 12345, 6) {
        Ok(()) => println!("ok"),
        Err(e) => println!("err {:?} {}", e.kind(), e),
    }
    println!("left {}", s.left);
    Ok(())
}
