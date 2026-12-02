//@ milestone: M5
// Bug 20: a `&T` with `T: ?Sized` (T = str at the instance) formatted
// through the generic Display/Debug marker keeps its metadata: the
// reference itself goes to the `&T` thunk, not a thin pointer to `*x`.
use std::fmt::{Debug, Display};
struct P(i32);
impl Display for P {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "P{}", self.0) }
}
fn show<T: Display + ?Sized>(x: &T) -> String { format!("{}", x) }
fn show2<T: Display + ?Sized>(x: &&T) -> String { format!("[{}]", x) }
fn dbg<T: Debug + ?Sized>(x: &T) -> String { format!("{:?}", x) }
fn pr<T: Display + ?Sized>(x: &T) { println!("pr {} {:>8}|", x, x); }
fn sized<T: Display>(x: T) -> String { format!("{}", x) }
fn main() {
    let t = show("hello");
    println!("{} {}", t, t.len());
    println!("{}", show2(&"wo"));
    println!("{} {} {}", show(&5), show(&P(3)), show(&String::from("s")));
    println!("{} {}", dbg("q\"x"), dbg(&7u8));
    pr("ab");
    pr(&P(9));
    println!("{}", "hi".to_string());
    let s: &str = "xyz";
    println!("{} {}", s.to_string(), 42.to_string());
    println!("{}", sized(1.5));
}
