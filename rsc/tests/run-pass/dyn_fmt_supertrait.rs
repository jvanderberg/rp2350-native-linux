//@ milestone: M6
// G136: `{}`/`{:?}` of a `&dyn Er` (Er: Display + Debug), a Box<dyn Er> and
// through a fn: the vtable's fmt, not a self-recursive thunk (a hang).
use std::fmt;
trait Er: fmt::Display + fmt::Debug {}
#[derive(Debug)]
struct P(u32);
impl fmt::Display for P {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "p{}", self.0) }
}
impl Er for P {}
fn show(e: &dyn Er) -> String { format!("<{}|{:?}|{:>5}>", e, e, e) }
fn main() {
    let p = P(3);
    let d: &dyn Er = &p;
    println!("start");
    println!("{} {:?}", d, d);
    let b: Box<dyn Er> = Box::new(P(4));
    println!("{} {:?} {}", b, b, show(&*b));
    let v: Vec<Box<dyn Er>> = vec![Box::new(P(5)), Box::new(P(6))];
    for e in &v { print!("{} ", e); }
    println!();
}
