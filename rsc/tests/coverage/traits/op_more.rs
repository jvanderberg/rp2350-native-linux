//@ rank: 3
//@ item: AddAssign, Neg, Mul<f64>, Sub, Index/IndexMut
//@ src: Book 19.2
use std::ops::{AddAssign, Index, IndexMut, Mul, Neg, Sub};
#[derive(Debug, Clone, Copy, PartialEq)]
struct V(f64, f64);
impl AddAssign for V { fn add_assign(&mut self, o: V) { self.0 += o.0; self.1 += o.1; } }
impl Sub for V { type Output = V; fn sub(self, o: V) -> V { V(self.0 - o.0, self.1 - o.1) } }
impl Neg for V { type Output = V; fn neg(self) -> V { V(-self.0, -self.1) } }
impl Mul<f64> for V { type Output = V; fn mul(self, k: f64) -> V { V(self.0 * k, self.1 * k) } }
struct Grid { w: usize, cells: Vec<u8> }
impl Index<(usize, usize)> for Grid { type Output = u8; fn index(&self, (x, y): (usize, usize)) -> &u8 { &self.cells[y * self.w + x] } }
impl IndexMut<(usize, usize)> for Grid { fn index_mut(&mut self, (x, y): (usize, usize)) -> &mut u8 { &mut self.cells[y * self.w + x] } }
fn main() {
    let mut a = V(1.0, 2.0);
    a += V(0.5, 0.5);
    println!("{:?} {:?} {:?}", a, -a, (a - V(1.0, 1.0)) * 2.0);
    let mut g = Grid { w: 2, cells: vec![0; 4] };
    g[(1, 1)] = 7;
    println!("{} {:?}", g[(1, 1)], g.cells);
}
