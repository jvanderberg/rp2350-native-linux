//@ milestone: M5
//@ expect: E0382
// M5 5b: moving a Box's contents twice.

fn main() {
    let b = Box::new(String::from("x"));
    let s = *b;
    let t = *b;
    let _ = s.len() + t.len();
}
