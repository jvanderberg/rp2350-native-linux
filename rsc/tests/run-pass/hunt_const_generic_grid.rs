//@ milestone: M6
// B-hunt (G3): two const params ([[u8; W]; H]) with iter_mut, array patterns on &mut
trait Fill { fn fill_with(&mut self, v: u8); fn rows(&self) -> usize; }
impl<const W: usize, const H: usize> Fill for [[u8; W]; H] {
    fn fill_with(&mut self, v: u8) { for row in self.iter_mut() { for c in row.iter_mut() { *c = v; } } }
    fn rows(&self) -> usize { self.len() }
}
trait Sum2 { fn sum2(&self) -> u32; }
impl<const N: usize> Sum2 for [u8; N] { fn sum2(&self) -> u32 { self.iter().map(|&x| x as u32).sum() } }
fn col<'a>(g: &'a [[u8; 3]; 2], c: usize) -> Vec<&'a u8> { g.iter().map(|r| &r[c]).collect() }
fn main() {
    let mut g = [[0u8; 3]; 2];
    g.fill_with(2);
    g[1][2] = 9;
    let c = col(&g, 2);
    println!("{:?} {}", c, g.rows());
    let tot: u32 = g.iter().map(|r| r.sum2()).sum();
    println!("{}", tot);
    let [top, bot] = &mut g;
    top[0] = bot[2];
    std::mem::swap(top, bot);
    println!("{:?}", g);
    let mut pair = [String::from("a"), String::from("b")];
    let [x, y] = &mut pair;
    x.push_str(y);
    println!("{:?} {}", pair, [1u8, 2, 3].sum2());
}
