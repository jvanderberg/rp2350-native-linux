//@ milestone: M6
// G251: a format argument computed from a temporary (a Ref guard from a
// RefCell temporary) is dropped before that temporary, as rustc's
// temporaries drop in reverse order at the statement's end
use std::cell::RefCell;
use std::fmt;
struct N(&'static str);
impl Drop for N {
    fn drop(&mut self) { println!("drop {}", self.0); }
}
struct G<'a>(&'a N, &'static str);
impl Drop for G<'_> {
    fn drop(&mut self) { println!("drop guard {} of {}", self.1, self.0 .0); }
}
impl fmt::Display for G<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{}/{}", self.0 .0, self.1) }
}
fn guard<'a>(n: &'a N, t: &'static str) -> G<'a> { G(n, t) }
fn mk() -> RefCell<u8> { RefCell::new(1) }
fn main() {
    println!("{:?}", mk().borrow());
    let c = RefCell::new(vec![1, 2]);
    println!("{:?} {}", c.borrow(), c.borrow().len());
    c.borrow_mut().push(3);
    println!("{} {}", guard(&N("a"), "x"), guard(&N("b"), "y"));
    println!("{}", format!("{}", guard(&N("c"), "z")).len());
    println!("end");
}
