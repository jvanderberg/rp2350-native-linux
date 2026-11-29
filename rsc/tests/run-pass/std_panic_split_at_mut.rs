//@ milestone: M6
// split_at_mut past the end panics at its caller (#[track_caller], as core's).
fn f(v: &mut [u8], m: usize) -> usize {
    let (a, b) = v.split_at_mut(m);
    a.len() * 10 + b.len()
}
fn main() {
    let mut v = [1u8, 2, 3];
    println!("{}", f(&mut v, 1));
    println!("{}", f(&mut v, 4));
}
