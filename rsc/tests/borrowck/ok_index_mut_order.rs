//@ milestone: M5
//@ expect: accept
// An overloaded index's autoref (`&mut v` for IndexMut, `&v` for Index)
// is taken before the index is evaluated, as rustc's: these read `v` only
// before that borrow (the right-hand side of `=` and of a primitive `+=`
// first) or through a shared one.
use std::ops::{Index, IndexMut};
struct G { c: [u32; 4] }
impl Index<usize> for G { type Output = u32; fn index(&self, i: usize) -> &u32 { &self.c[i] } }
impl IndexMut<usize> for G { fn index_mut(&mut self, i: usize) -> &mut u32 { &mut self.c[i] } }
fn main() {
    let mut v = vec![1u32, 2, 3];
    v[0] = v.len() as u32;
    v[2] = v[0];
    v[1] += v[2];
    let n = v[v.len() - 1];
    let i = v.len() - 2;
    v[i] = n;
    let mut g = G { c: [0; 4] };
    g[1] = g[0] + 1;
    g[3] = g[1];
    g[2] += g[1];
    let k = g[g[1] as usize];
    let w = &mut v;
    w[0] = k;
    println!("{:?} {}", v, g[2]);
}
