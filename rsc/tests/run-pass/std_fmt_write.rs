//@ milestone: M5
//@ std-lite: oracle-only
// fmt::Write: String's write_str and write_char (UTF-8), through a generic
// `W: Write`, a user impl with write_char's default (each char's UTF-8
// through write_str), and write!/writeln! into the same String beside the
// calls. (Oracle-only: std/fmt.rs is rsc-only, the host's fmt is core's,
// and a user impl's `Ok(())` would be std-lite's Result there.)
use std::fmt::{self, Write};

struct Count {
    calls: u32,
    bytes: usize,
}

impl Write for Count {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.calls += 1;
        self.bytes += s.len();
        Ok(())
    }
}

struct Upper {
    out: String,
}

impl fmt::Write for Upper {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let b = s.as_bytes();
        let mut i = 0;
        while i < b.len() {
            let c = b[i];
            if c >= b'a' && c <= b'z' {
                self.out.push((c - 32) as char);
            } else if c < 0x80 {
                self.out.push(c as char);
            } else {
                self.out.push('?');
            }
            i += 1;
        }
        Ok(())
    }
}

fn greet<W: Write>(w: &mut W, name: &str) -> fmt::Result {
    w.write_str("hi ")?;
    w.write_str(name)?;
    w.write_char('!')
}

fn main() {
    let mut s = String::new();
    s.write_str("abc").unwrap();
    s.write_char('é').unwrap();
    s.write_char('€').unwrap();
    s.write_char('🦀').unwrap();
    println!("{} {}", s, s.len());

    let r = greet(&mut s, "bob");
    println!("{} {:?}", s, r);
    write!(s, " [{}]", 42).unwrap();
    writeln!(s, " {:>4}", "x").unwrap();
    s.write_str("end").unwrap();
    println!("{:?}", s);

    let mut c = Count { calls: 0, bytes: 0 };
    greet(&mut c, "ann").unwrap();
    c.write_char('a').unwrap();
    c.write_char('ñ').unwrap();
    c.write_char('🦀').unwrap();
    println!("{} {}", c.calls, c.bytes);

    let mut u = Upper { out: String::new() };
    greet(&mut u, "zoë").unwrap();
    u.write_char('q').unwrap();
    println!("{}", u.out);
}
