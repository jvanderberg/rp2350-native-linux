//@ milestone: M6
//@ expect: E0597
// B-hunt: a &'a dyn Display chosen from two borrows, one dying first (G136)
use std::fmt::Display;
fn longest<'a>(a: &'a dyn Display, b: &'a dyn Display) -> &'a dyn Display { if a.to_string().len() > 1 { a } else { b } }
fn main() {
    let x = String::from("a");
    let l;
    { let y = String::from("bb"); l = longest(&x, &y); }
    println!("{}", l);
}
