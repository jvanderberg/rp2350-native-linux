//@ milestone: M5
// std::fmt::Write as a trait: a user impl with write_str only, its
// write_char the default (UTF-8 through write_str), called directly and
// through a generic `W: fmt::Write`; write! into a String beside it.
use std::fmt::{self, Write};
struct Count {
    bytes: usize,
    calls: u32,
}
impl Write for Count {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.bytes += s.len();
        self.calls += 1;
        Ok(())
    }
}
fn put<W: Write>(w: &mut W, s: &str) -> fmt::Result {
    w.write_str(s)?;
    w.write_char('é')?;
    w.write_char('!')
}
fn main() {
    let mut c = Count { bytes: 0, calls: 0 };
    c.write_char('a').unwrap();
    c.write_char('\u{1F600}').unwrap();
    put(&mut c, "xyz").unwrap();
    println!("{} {}", c.bytes, c.calls);
    let mut s = String::new();
    writeln!(s, "{}-{}", c.bytes, c.calls).unwrap();
    print!("{}", s);
}
