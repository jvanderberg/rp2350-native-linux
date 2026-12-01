//@ milestone: M6
// B-hunt: array::from_fn returning references into &self, nested from_fn, flatten().fuse() and filter().cloned().fuse() between &mut self calls
struct Grid { cells: [[u8; 3]; 3] }
impl Grid {
    fn row(&self, r: usize) -> [&u8; 3] { std::array::from_fn(|c| &self.cells[r][c]) }
    fn bump(&mut self) { for r in self.cells.iter_mut() { for c in r.iter_mut() { *c += 1; } } }
}
fn main() {
    let mut g = Grid { cells: std::array::from_fn(|r| std::array::from_fn(|c| (r * 3 + c) as u8)) };
    let s: u32 = g.row(1).iter().map(|x| **x as u32).sum();
    g.bump();
    let r = g.row(2);
    let v: Vec<u8> = r.iter().map(|x| **x).collect();
    g.bump();
    let mut it = g.cells.iter().flatten().fuse();
    let mut seen = 0u32;
    while let Some(x) = it.next() { seen += *x as u32; }
    let words = ["x", "yy"];
    let mut pick = words.iter().filter(|w| w.len() > 1).cloned().fuse();
    let p = pick.next();
    g.cells[0][0] = 9;
    println!("{} {:?} {} {:?} {}", s, v, seen, p, g.cells[0][0]);
}
