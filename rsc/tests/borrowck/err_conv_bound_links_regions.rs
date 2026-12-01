//@ milestone: M6
//@ expect: E0505
//@ known: S, B: a callee's bound (`U: From<T>`) relates its type arguments' regions only through the impl it selects, which never reaches borrowck (G205)
// G205: the same through a generic fn of our own.
fn conv<T, U: From<T>>(t: T) -> U { U::from(t) }
struct Tok<'a>(&'a str);
impl<'a> From<&'a str> for Tok<'a> { fn from(s: &'a str) -> Self { Tok(s) } }
fn main() { let s = String::from("x"); let t: Tok = conv(s.as_str()); drop(s); println!("{}", t.0); }
