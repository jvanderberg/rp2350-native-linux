//@ rank: 2
//@ item: impl<T: Display> Display for Wrapper<T>
//@ src: Book 10.2
use std::fmt;
struct Wrapper<T>(T);
impl<T: fmt::Display> fmt::Display for Wrapper<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "[{}]", self.0) }
}
struct Pair<T> { a: T, b: T }
impl<T: fmt::Display + PartialOrd> Pair<T> {
    fn largest(&self) -> String { if self.a > self.b { format!("{}", self.a) } else { format!("{}", self.b) } }
}
fn main() {
    println!("{} {} {}", Wrapper(5), Wrapper("s"), Wrapper(Wrapper(1.5)));
    println!("{}", Pair { a: 3, b: 9 }.largest());
}
