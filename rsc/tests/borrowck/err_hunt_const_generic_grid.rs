//@ milestone: M6
//@ expect: E0502
// B-hunt: a [[u8; W]; H] impl's &mut self while a row is borrowed (G3)
trait Fill { fn fill_with(&mut self, v: u8); }
impl<const W: usize, const H: usize> Fill for [[u8; W]; H] {
    fn fill_with(&mut self, v: u8) { for row in self.iter_mut() { for c in row.iter_mut() { *c = v; } } }
}
fn main() {
    let mut g = [[0u8; 3]; 2];
    let first = &g[0];
    g.fill_with(1);
    println!("{:?}", first);
}
