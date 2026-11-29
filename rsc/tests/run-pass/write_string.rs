//@ milestone: M5
// `write!`/`writeln!` into a String (`use std::fmt::Write;`): a local
// String by its autoref, a `&mut String` parameter, a field, the result
// checked and `?`-propagated, a Display impl writing through a Formatter
// beside them.
use std::fmt::Write;
use std::fmt;
struct P { x: i32 }
impl fmt::Display for P {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "P({})", self.x) }
}
struct Log { buf: String, n: u32 }
fn add(out: &mut String, i: u32) -> fmt::Result {
    write!(out, "[{}]", i)?;
    writeln!(out, " {:>3}", i * i)
}
fn main() {
    let mut s = String::new();
    write!(s, "a={} b={:?}", 1, "two").unwrap();
    writeln!(s).unwrap();
    writeln!(s, "{}", P { x: 7 }).unwrap();
    let r = write!(s, "{:04}", 42);
    println!("{}{} {}", s, r.is_ok(), s.len());
    let mut t = String::from("x");
    let mut i = 0;
    while i < 3 {
        add(&mut t, i).unwrap();
        i += 1;
    }
    print!("{}", t);
    let mut l = Log { buf: String::new(), n: 0 };
    while l.n < 2 {
        write!(l.buf, "{},", l.n).unwrap();
        l.n += 1;
    }
    let m = &mut l.buf;
    write!(m, "end").unwrap();
    println!("{}", l.buf);
}
