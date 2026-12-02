//@ milestone: M5
//@ expect: accept
// M5 5b: `*b = v` after moving the contents out puts them back.

fn main() {
    let mut b = Box::new(String::from("x"));
    let s = *b;
    *b = String::from("y");
    let _ = s.len() + b.len();
}
