//@ milestone: M5

fn main() {
    let mut s = String::from("ab");
    s.insert_str(1, "x");
    s.remove(3);
}
