//@ milestone: M6
// split_at past the end panics at its caller.
fn f(v: &[u8], m: usize) -> usize {
    let (a, b) = v.split_at(m);
    a.len() * 10 + b.len()
}
fn main() {
    let v = [1u8, 2, 3];
    println!("{}", f(&v, 3));
    println!("{}", f(&v, 4));
}
