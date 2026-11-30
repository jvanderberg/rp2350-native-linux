//@ milestone: M6
// B-hunt (G134): `?` through From impls into an error holding a borrow, and a blanket From<E> for Box<dyn Tr + 'a>
use std::fmt;
use std::num::ParseIntError;
#[derive(Debug)]
enum PErr<'a> { Num(ParseIntError), Bad(&'a str), Empty }
impl<'a> From<ParseIntError> for PErr<'a> { fn from(e: ParseIntError) -> Self { PErr::Num(e) } }
impl<'a> fmt::Display for PErr<'a> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self { PErr::Num(e) => write!(f, "num: {}", e), PErr::Bad(s) => write!(f, "bad: {}", s), PErr::Empty => write!(f, "empty") }
    }
}
trait MyError: fmt::Debug + fmt::Display {}
impl<'a> MyError for PErr<'a> {}
#[derive(Debug)]
struct Msg(String);
impl fmt::Display for Msg { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str(&self.0) } }
impl MyError for Msg {}
impl<'a, E: MyError + 'a> From<E> for Box<dyn MyError + 'a> { fn from(e: E) -> Self { Box::new(e) } }
impl<'a> From<&str> for Box<dyn MyError + 'a> { fn from(s: &str) -> Self { Box::new(Msg(s.to_string())) } }
fn field<'a>(line: &'a str) -> Result<(&'a str, i32), PErr<'a>> {
    let mut it = line.split('=');
    let k = it.next().ok_or(PErr::Empty)?;
    let v = it.next().ok_or(PErr::Bad(line))?;
    let n: i32 = v.trim().parse()?;
    Ok((k.trim(), n))
}
fn all<'a>(src: &'a str, out: &mut Vec<(&'a str, i32)>) -> Result<i32, PErr<'a>> {
    let mut sum = 0;
    for l in src.lines() {
        if l.is_empty() { continue; }
        let (k, n) = field(l)?;
        out.push((k, n));
        sum += n;
    }
    Ok(sum)
}
fn boxed(s: &str) -> Result<i32, Box<dyn MyError + '_>> {
    let (_, n) = field(s)?;
    if n < 0 { return Err("negative".into()); }
    if n > 100 { return Err(Box::new(Msg(format!("big {}", n)))); }
    Ok(n)
}
fn main() {
    let src = String::from("a = 1\nb = 2\n\nc=30");
    let mut v = Vec::new();
    let r = all(&src, &mut v);
    println!("{:?} {:?}", r.map_err(|e| e.to_string()), v);
    let bad = String::from("x\ny=3");
    let mut w = Vec::new();
    match all(&bad, &mut w) { Ok(n) => println!("{}", n), Err(e) => println!("err {} {:?}", e, w) }
    for s in ["k=5", "k=-1", "k=500", "k=z", "k"] {
        match boxed(s) { Ok(n) => println!("ok {}", n), Err(e) => println!("e {}", e) }
    }
}
