//@ milestone: M5
//@ expect: accept
// M5 5b: contents moved on one path only (a drop flag), the Box dropped at
// the end either way.

fn cond(n: u32) -> bool {
    n > 1
}

fn main() {
    let b = Box::new(String::from("x"));
    if cond(2) {
        let s = *b;
        let _ = s.len();
    }
}
