//@ milestone: M6
//@ expect: accept
// G154: a trait's own lifetime parameters in its methods' signatures
trait FromSlice<'a, T>: Sized { fn from_slice(a: &'a [T]) -> Option<Self>; }
impl<'a> FromSlice<'a, u8> for u16 {
    fn from_slice(a: &'a [u8]) -> Option<u16> { if a.len() == 2 { Some(a[0] as u16 | (a[1] as u16) << 8) } else { None } }
}
trait Parse<'a> {
    fn rest(&self) -> &'a str;
    fn word(&mut self) -> Option<&'a str>;
    // a default body naming the trait's lifetime
    fn first(&mut self) -> &'a str { let w: &'a str = self.word().unwrap_or(""); w }
}
struct P<'a> { s: &'a str }
impl<'a> Parse<'a> for P<'a> {
    fn rest(&self) -> &'a str { self.s }
    fn word(&mut self) -> Option<&'a str> {
        let s = self.s.trim_start();
        if s.is_empty() { return None; }
        let i = s.find(' ').unwrap_or(s.len());
        self.s = &s[i..];
        Some(&s[..i])
    }
}
// a generic user: the words outlive the parser's borrow
fn words<'a, T: Parse<'a>>(p: &mut T) -> Vec<&'a str> {
    let mut v = Vec::new();
    while let Some(w) = p.word() { v.push(w); }
    v
}
trait Get<'a, T: 'a> { fn get(&self) -> &'a T; }
struct W<'a>(&'a i32);
impl<'a> Get<'a, i32> for W<'a> { fn get(&self) -> &'a i32 { self.0 } }
fn main() {
    let src = String::from("ab cd ef");
    let ws;
    {
        let mut p = P { s: &src };
        let f = p.first();
        ws = words(&mut p);
        println!("{} {:?} [{}]", f, ws, p.rest());
    }
    println!("{:?} {:?}", u16::from_slice(&[1, 2]), <u16 as FromSlice<u8>>::from_slice(&[1]));
    let x = 5;
    let r;
    { let w = W(&x); r = w.get(); }
    println!("{} {}", ws.len(), r);
}
