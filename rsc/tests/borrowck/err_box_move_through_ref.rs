//@ milestone: M5
//@ expect: E0507
// M5 5b: out of a Box behind a reference is a move through the reference.

fn f(r: &Box<String>) -> String {
    **r
}

fn main() {
    let b = Box::new(String::from("x"));
    let _ = f(&b).len();
}
