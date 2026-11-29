//@ milestone: M6
//@ std-lite: oracle-only
// std-lite's io::Error and ErrorKind (Display and Debug as rustc's), the
// io::Result alias with `?`, Write for Vec<u8> (write! into it waits on
// 3.5.3), write_all on a writer that
// stops, read_to_string's all-or-nothing on invalid UTF-8, and Read,
// BufRead and Write for `&mut`.
use std::io::{self, BufRead, Error, ErrorKind, Read, Write};

struct Half {
    left: usize,
}

impl Write for Half {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = if b.len() < self.left { b.len() } else { self.left };
        self.left -= n;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn parse(s: &str) -> io::Result<i32> {
    match s.parse::<i32>() {
        Ok(v) => Ok(v),
        Err(_) => Err(Error::from(ErrorKind::InvalidData)),
    }
}

fn sum(a: &str, b: &str) -> io::Result<i32> {
    Ok(parse(a)? + parse(b)?)
}

/// Generic over the readers and writers, called with `&mut` ones.
fn copy_upper<R: BufRead, W: Write>(mut r: R, mut w: W) -> io::Result<usize> {
    let mut line = String::new();
    let mut n = 0;
    while r.read_line(&mut line)? > 0 {
        w.write_all(line.to_ascii_uppercase().as_bytes())?;
        n += 1;
        line.clear();
        if n == 2 {
            break;
        }
    }
    w.flush()?;
    Ok(n)
}

fn main() {
    let kinds = [ErrorKind::NotFound, ErrorKind::PermissionDenied, ErrorKind::WouldBlock, ErrorKind::InvalidInput, ErrorKind::UnexpectedEof, ErrorKind::Other, ErrorKind::OutOfMemory];
    for k in kinds.iter() {
        println!("{:?}: {}", k, k);
    }
    let e = Error::from(ErrorKind::BrokenPipe);
    println!("{} | {:?} | {:?}", e, e, e.raw_os_error());
    let e = Error::from_raw_os_error(2);
    println!("{} | {:?} | {:?}", e, e.kind(), e.raw_os_error());
    let e = Error::from_raw_os_error(13);
    println!("{:?}", e);
    println!("{:?} {:?}", sum("2", "40"), sum("2", "x").map_err(|e| e.kind()));
    let mut v: Vec<u8> = Vec::new();
    v.write_all(b"1+2").unwrap();
    println!("{:?} {:?}", v.write(b"=3").unwrap(), v.flush().unwrap());
    println!("{:?}", v);
    let mut h = Half { left: 5 };
    match h.write_all(b"0123456789") {
        Ok(()) => println!("wrote all"),
        Err(e) => println!("{:?}: {}", e.kind(), e),
    }
    let mut b: &[u8] = b"ok \xff bad";
    let mut s = String::from("kept");
    match b.read_to_string(&mut s) {
        Ok(n) => println!("ok {}", n),
        Err(e) => println!("{:?} {} {:?}", e.kind(), e, s),
    }
    let mut src: &[u8] = b"one\ntwo\nthree\n";
    let mut out: Vec<u8> = Vec::new();
    println!("{:?}", copy_upper(&mut src, &mut out).map_err(|e| e.kind()));
    println!("{:?} {:?}", out, io::read_to_string(&mut src).map_err(|e| e.kind()));
    let mut c: &[u8] = b"a\xffb\nnext\n";
    let mut t = String::new();
    println!("{:?} {:?}", c.read_line(&mut t).map_err(|e| e.kind()), t);
    t.clear();
    println!("{:?} {:?}", c.read_line(&mut t).map_err(|e| e.kind()), t);
}
