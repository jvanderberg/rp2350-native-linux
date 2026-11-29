//@ milestone: M6
// G25: std's str::Pattern shape, a direct impl for char beside a blanket
// impl for FnMut(char) -> bool (no overlap: char is no closure), used
// with a char, a closure and a fn item.
trait Pat {
    fn hit(&mut self, c: char) -> bool;
}
impl Pat for char {
    fn hit(&mut self, c: char) -> bool {
        *self == c
    }
}
impl<F: FnMut(char) -> bool> Pat for F {
    fn hit(&mut self, c: char) -> bool {
        self(c)
    }
}
fn find<P: Pat>(s: &str, mut p: P) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if p.hit(b[i] as char) {
            return Some(i);
        }
        i += 1;
    }
    None
}
fn is_digit(c: char) -> bool {
    c >= '0' && c <= '9'
}
fn main() {
    let s = "ab3c d";
    let mut calls = 0;
    println!("{:?} {:?}", find(s, 'c'), find(s, 'z'));
    println!("{:?}", find(s, |c| { calls += 1; c == ' ' }));
    println!("{:?} {}", find(s, is_digit), calls);
}
