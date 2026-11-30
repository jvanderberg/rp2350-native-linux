//@ milestone: M6
//@ expect: E0502
// B-hunt: a const-generic array impl's &mut element borrow held across a & borrow (G3)
trait Grid { type T; fn cell(&self, i: usize) -> &Self::T; fn cell_mut(&mut self, i: usize) -> &mut Self::T; }
impl<T, const N: usize> Grid for [T; N] {
    type T = T;
    fn cell(&self, i: usize) -> &T { &self[i] }
    fn cell_mut(&mut self, i: usize) -> &mut T { &mut self[i] }
}
fn main() {
    let mut a = [1, 2, 3];
    let r = a.cell_mut(0);
    let c = a.cell(1);
    *r += *c;
}
