//@ milestone: M6
// G113: a field whose ADT has a hidden parameter (G6, its bound's
// `I::Item`) at a type with a lifetime: the hidden argument's region slots
// are the written argument's (`W<Iter<'a, u8>>`'s `&'a u8`), not elided
// ones (E0106 in a field).
struct W<I: Iterator> { it: I, x: Option<I::Item> }
struct L<'a> { w: W<std::str::Chars<'a>> }
struct M<'a> { w: W<std::slice::Iter<'a, u8>>, tag: &'a str }
impl<'a> M<'a> {
    fn new(v: &'a [u8], tag: &'a str) -> M<'a> { let mut it = v.iter(); let x = it.next(); M { w: W { it, x }, tag } }
    fn rest(&mut self) -> u32 { let mut s = 0; for &b in self.w.it.by_ref() { s += b as u32; } s }
}
fn main() {
    let s = String::from("hey");
    let mut l = L { w: W { it: s.chars(), x: None } };
    l.w.x = l.w.it.next();
    let v = vec![7u8, 8, 9];
    let mut m = M::new(&v, "m");
    let r = m.rest();
    println!("{:?} {:?} {:?} {} {}", l.w.x, l.w.it.as_str(), m.w.x, r, m.tag);
}
