//@ milestone: M6
// G47: an enum glob import brings its struct variants into the type namespace too
// (`B { x }` in an expression or pattern), at module and fn level, as rustc.
use std::fmt;
enum MyError { NotFound { name: String }, Bad(u8), Other }
impl fmt::Display for MyError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use MyError::*;
        match self { NotFound { name } => write!(f, "nf {}", name), Bad(c) => write!(f, "bad {}", c), Other => write!(f, "other") }
    }
}
mod m { pub enum K { P { a: i32 }, Q } }
use m::K::P;
fn main() {
    use MyError::*;
    for e in [NotFound { name: String::from("x") }, Bad(2), Other] { println!("{}", e); }
    let k = P { a: 4 }; if let P { a } = k { println!("{}", a); }
    let _ = m::K::Q;
}
