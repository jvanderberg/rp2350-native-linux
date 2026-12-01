//@ milestone: M6
//@ expect: E0502
// G194: format_args borrows every argument until the call: the (&mut, &mut)
// result of split(&mut v) is live while `v` is formatted.
fn split(v: &mut [i32]) -> (&mut [i32], &mut [i32]) { let mid = v.len() / 2; let (a, b) = v.split_at_mut(mid); (a, b) }
fn one(v: &mut [i32]) -> &mut [i32] { v }
fn tup(v: &mut [i32]) -> (&mut [i32], i32) { (v, 1) }
fn main() { let mut v = vec![1, 2, 3, 4, 5]; let (x, y) = split(&mut v); println!("{:?} {:?} {:?}", x, y, v); }
