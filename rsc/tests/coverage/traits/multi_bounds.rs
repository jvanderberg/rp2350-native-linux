//@ rank: 2
//@ item: T: Display + Clone, where clauses
//@ src: Book 10.2
use std::fmt::{Debug, Display};
fn show<T: Display + Clone>(t: &T) -> String {
    let c = t.clone();
    format!("<{c}>")
}
fn some_function<T, U>(t: &T, u: &U) -> String
where
    T: Display + Clone,
    U: Clone + Debug,
{
    format!("{} {:?}", t, u.clone())
}
fn main() {
    println!("{}", show(&5));
    println!("{}", some_function(&"a", &vec![1]));
}
