//@ milestone: M6
//@ std-lite: oracle-only
// G145: Read::read_exact as std 1.97's: the default (read until full,
// Interrupted retried, a 0 first is UnexpectedEof with what was read left
// in the buffer), &[u8]'s (too short: used up, nothing copied), BufReader's
// (from the buffer when it holds enough), and &mut R's forward.
use std::io::{self, BufRead, BufReader, ErrorKind, Read};

/// Hands out at most `step` bytes per read, with an Interrupted error
/// before every third read; logs each call.
struct Trickle {
    data: Vec<u8>,
    pos: usize,
    step: usize,
    calls: u32,
    log: Vec<String>,
}

impl Read for Trickle {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.calls += 1;
        if self.calls % 3 == 0 {
            self.log.push(format!("read({}) -> Interrupted", buf.len()));
            return Err(io::Error::from(ErrorKind::Interrupted));
        }
        let n = buf.len().min(self.step).min(self.data.len() - self.pos);
        buf[..n].copy_from_slice(&self.data.as_slice()[self.pos..self.pos + n]);
        self.pos += n;
        self.log.push(format!("read({}) -> {}", buf.len(), n));
        Ok(n)
    }
}

fn trickle(data: &[u8], step: usize) -> Trickle {
    let mut v = Vec::new();
    v.extend_from_slice(data);
    Trickle { data: v, pos: 0, step, calls: 0, log: Vec::new() }
}

fn joined(log: &[String]) -> String {
    let mut s = String::new();
    for (i, l) in log.iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        s.push_str(l);
    }
    s
}

fn show(r: io::Result<()>) -> String {
    match r {
        Ok(()) => String::from("Ok"),
        Err(e) => format!("Err({:?} / {} / {:?})", e.kind(), e, e),
    }
}

fn main() {
    // &[u8]
    let mut s: &[u8] = b"abcdefg";
    let mut four = [0u8; 4];
    println!("slice 4: {} {:?} rest {:?}", show(s.read_exact(&mut four)), four, s);
    let mut big = [9u8; 5];
    println!("slice 5 of 3: {} {:?} rest {:?}", show(s.read_exact(&mut big)), big, s);
    println!("slice 0 of 0: {}", show(s.read_exact(&mut [])));

    // the default, over a reader with short reads and Interrupted
    let mut t = trickle(b"0123456789", 3);
    let mut buf = [0u8; 8];
    println!("trickle 8: {} {:?}", show(t.read_exact(&mut buf)), std::str::from_utf8(&buf));
    println!("  {}", joined(&t.log));
    let mut buf = [b'.'; 4];
    println!("trickle 4 of 2: {} {:?}", show(t.read_exact(&mut buf)), std::str::from_utf8(&buf));
    println!("  {}", joined(&t.log.as_slice()[t.log.len() - 3..]));

    // &mut R forwards
    let mut t = trickle(b"xyz", 2);
    let r = &mut t;
    let mut two = [0u8; 2];
    println!("&mut: {} {:?} calls {}", show(r.read_exact(&mut two)), two, t.calls);

    // BufReader: from the buffer, then the default for a read past it
    let mut br = BufReader::new(trickle(b"hello, world", 5));
    let first = br.fill_buf().map(|b| b.len());
    let mut three = [0u8; 3];
    println!("buf 3: {} {:?} (filled {:?})", show(br.read_exact(&mut three)), std::str::from_utf8(&three), first);
    let mut six = [0u8; 6];
    println!("buf 6: {} {:?}", show(br.read_exact(&mut six)), std::str::from_utf8(&six));
    let mut rest = [0u8; 9];
    println!("buf 9 of 3: {} {:?}", show(br.read_exact(&mut rest)), &rest[..3]);
    println!("  {}", joined(&br.get_ref().log));

    // the usual header idiom
    let mut input: &[u8] = &[0, 0, 0, 5, b'h', b'e', b'l', b'l', b'o', 1];
    let mut len = [0u8; 4];
    input.read_exact(&mut len).unwrap();
    let mut body = vec![0u8; u32::from_be_bytes(len) as usize];
    input.read_exact(&mut body).unwrap();
    println!("framed: {:?}, left {}", std::str::from_utf8(&body), input.len());
}
