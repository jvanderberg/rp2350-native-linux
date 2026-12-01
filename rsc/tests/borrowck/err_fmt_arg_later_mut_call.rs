//@ milestone: M6
//@ expect: E0502
//@ known: borrowck: rsc borrows a format argument at its piece, not when it is evaluated, so a later argument's code may take it mutably (G239, deferred)
// G239: a later argument passes `&mut v` while `v` (after a tuple) is borrowed for `{:?}`
fn bump(v: &mut Vec<i32>) -> usize { v.push(0); v.len() }
fn main() { let mut v = vec![1]; let t = (1, 2); println!("{:?} {:?} {}", t, v, bump(&mut v)); }
