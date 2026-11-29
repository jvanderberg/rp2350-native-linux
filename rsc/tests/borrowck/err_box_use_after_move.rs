//@ milestone: M5
//@ expect: E0382
// M5 5b: `*b` moved out leaves b partly moved; using b is E0382.

fn take(_b: Box<String>) {}

fn main() {
    let b = Box::new(String::from("x"));
    let s = *b;
    take(b);
    let _ = s.len();
}
