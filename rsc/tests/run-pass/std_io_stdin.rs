//@ milestone: M6
//@ std-lite: oracle-only
// std-lite's io on stdin and stdout: read_line, BufRead::lines on a lock,
// read_to_string, BufRead and Read on &[u8], write_all and flush on
// stdout, its lock and a BufWriter (write! into an io::Write waits on 3.5.3).
use std::io::{self, BufRead, BufWriter, Read, Write};

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let mut first = String::new();
    let n = stdin.read_line(&mut first)?;
    println!("read_line {} {:?}", n, first);
    let mut count = 0;
    let mut lines = Vec::new();
    for line in stdin.lock().lines() {
        let line = line?;
        count += 1;
        if line.is_empty() {
            break;
        }
        lines.push(line);
    }
    println!("{} lines until the blank one: {:?}", count, lines);
    let mut rest = String::new();
    io::stdin().read_to_string(&mut rest)?;
    println!("rest {:?}", rest);
    let mut again = String::new();
    println!("at EOF {} {:?}", stdin.read_line(&mut again)?, again);

    let mut b: &[u8] = b"one\ntwo\r\nthree";
    let mut s = String::new();
    while b.read_line(&mut s)? > 0 {
        print!("[{}]", s.trim_end());
        s.clear();
    }
    println!();
    let mut r: &[u8] = b"abcdef";
    let mut buf = [0u8; 4];
    let k = r.read(&mut buf)?;
    println!("{} {:?} {:?}", k, &buf[..k], r);
    let mut v = Vec::new();
    r.read_to_end(&mut v)?;
    println!("{:?} {}", v, r.is_empty());

    let out = io::stdout();
    let mut lock = out.lock();
    lock.write_all(b"locked 1\n")?;
    lock.write_all(format!("{}-{}", 2, 3).as_bytes())?;
    lock.write_all(b"\n")?;
    lock.flush()?;
    let mut w = BufWriter::new(io::stdout());
    for i in 0..3 {
        w.write_all(format!("{} ", i * i).as_bytes())?;
    }
    w.write_all(b"\n")?;
    w.flush()?;
    io::stdout().write_all(b"done\n")?;
    eprintln!("to stderr");
    io::stderr().write_all(b"also stderr\n")?;
    Ok(())
}
