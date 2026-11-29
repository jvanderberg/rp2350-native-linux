//@ rank: 3
//@ item: a Display impl using f.pad, f.width(), f.alternate()
//@ src: std
use std::fmt;
struct Name(&'static str);
impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.pad(self.0)
    }
}
struct Hex(u32);
impl fmt::Display for Hex {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if f.alternate() { write!(f, "0x{:x}", self.0) } else { write!(f, "{:x}", self.0) }
    }
}
struct W;
impl fmt::Display for W {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:?}/{:?}", f.width(), f.precision())
    }
}
fn main() {
    println!("[{:>6}] [{:<6}] [{:^7}] [{:.2}]", Name("ab"), Name("ab"), Name("ab"), Name("abcdef"));
    println!("{} {:#}", Hex(255), Hex(255));
    println!("{} {:5.1}", W, W);
}
