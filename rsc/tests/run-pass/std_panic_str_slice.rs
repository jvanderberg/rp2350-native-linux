//@ milestone: M6
// Slicing a str off a char boundary panics at the index.
fn f(s: &str, i: usize) -> &str {
    &s[i..]
}
fn main() {
    println!("{}", f("aé", 1));
    println!("{}", f("aé", 2));
}
