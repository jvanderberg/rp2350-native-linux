//@ milestone: M5
//@ expect: E0597
// M5 5b: a loan of a Box's contents dies with the Box (it is owned, not
// behind a pointer).

fn main() {
    let r;
    {
        let b = Box::new(String::from("x"));
        r = &*b;
    }
    let _ = r.len();
}
