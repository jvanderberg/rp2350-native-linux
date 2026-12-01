//@ milestone: M6
//@ expect: E0502
// G194: a &mut argument formatted before the place it borrows
fn main() { let mut v = vec![1, 2, 3]; let x = &mut v; println!("{:?} {:?}", x, v); }
