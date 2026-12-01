//@ milestone: M6
//@ expect: E0505
// G205: the direct `Tok::from` call (the impl's own signature) is caught.
struct Tok<'a>(&'a str);
impl<'a> From<&'a str> for Tok<'a> { fn from(s: &'a str) -> Self { Tok(s) } }
fn main() { let s = String::from("x"); let t = Tok::from(s.as_str()); drop(s); println!("{}", t.0); }
