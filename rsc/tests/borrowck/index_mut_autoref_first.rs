//@ milestone: M5
//@ expect: E0502
// An overloaded IndexMut's `&mut g` is taken before the index is
// evaluated (no two-phase borrow for it, unlike a method call's
// autoref): the index's `g[0]` borrows `g` while that `&mut` lives.
use std::ops::{Index, IndexMut};
struct G { c: [usize; 4] }
impl Index<usize> for G { type Output = usize; fn index(&self, i: usize) -> &usize { &self.c[i] } }
impl IndexMut<usize> for G { fn index_mut(&mut self, i: usize) -> &mut usize { &mut self.c[i] } }
fn main() {
    let mut g = G { c: [0; 4] };
    g[g[0]] = 1;
}
