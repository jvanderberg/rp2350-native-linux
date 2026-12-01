//@ milestone: M6
// G177: a qualified path whose trait has a module path (A's q02_fmt_delegate)
//@ rank: 2
//@ item: delegating Display/Debug through `<T as fmt::Display>::fmt` (two segments)
use std::fmt;
struct Wrap(f64);
impl fmt::Display for Wrap {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { <f64 as fmt::Display>::fmt(&self.0, f) }
}
impl fmt::Debug for Wrap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "W(")?; <f64 as fmt::Debug>::fmt(&self.0, f)?; write!(f, ")") }
}
fn main() { println!("[{:>6.2}] {:?}", Wrap(3.14159), Wrap(1.5)); }
