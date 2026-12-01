//@ milestone: M6
// G177: a qualified path whose trait has a module path (A's q06_generic)
//@ rank: 3
//@ item: `<T as Trait>::f` in a generic body, T a parameter; fully qualified to pick one of two traits
trait Pilot { fn fly(&self) -> String; }
trait Wizard { fn fly(&self) -> String; }
struct H;
impl Pilot for H { fn fly(&self) -> String { "captain".into() } }
impl Wizard for H { fn fly(&self) -> String { "up".into() } }
fn both<T: Pilot + Wizard>(t: &T) -> String { format!("{} {}", <T as Pilot>::fly(t), <T as Wizard>::fly(t)) }
fn parse<T: std::str::FromStr>(s: &str) -> Option<T> { <T as std::str::FromStr>::from_str(s).ok() }
fn main() { println!("{} {:?}", both(&H), parse::<u16>("12")); }
