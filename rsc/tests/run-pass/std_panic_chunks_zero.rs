//@ milestone: M6
// G60: chunks(0) panics at the call (#[track_caller]), as core's.
fn rows(v: &[u8], n: usize) -> usize {
    v.chunks(n).count()
}
fn main() {
    let v = [1u8, 2, 3];
    println!("{} {}", rows(&v, 2), v.windows(2).count());
    println!("{}", rows(&v, 0));
}
