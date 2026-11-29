//@ rank: 2
//@ item: use of a module's items, nested {a, b}, glob *
//@ src: Book 7.4
mod util {
    pub fn a() -> i32 { 1 }
    pub fn b() -> i32 { 2 }
    pub mod deep { pub fn c() -> i32 { 3 } pub fn d() -> i32 { 4 } }
}
use std::collections::{HashMap, HashSet};
use std::fmt::{self, Display};
use util::{a, b, deep::*};
fn main() {
    let m: HashMap<i32, i32> = HashMap::new();
    let s: HashSet<i32> = HashSet::new();
    struct X;
    impl Display for X { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "X") } }
    println!("{} {} {} {} {} {} {}", a(), b(), c(), d(), m.len(), s.len(), X);
}
