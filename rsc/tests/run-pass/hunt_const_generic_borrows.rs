//@ milestone: M6
// B-hunt (G3): borrows through a const-generic array impl (&self / &mut self returning element borrows)
trait Grid { type T; fn cell(&self, i: usize) -> &Self::T; fn cell_mut(&mut self, i: usize) -> &mut Self::T; fn n(&self) -> usize; }
impl<T, const N: usize> Grid for [T; N] {
    type T = T;
    fn cell(&self, i: usize) -> &T { &self[i] }
    fn cell_mut(&mut self, i: usize) -> &mut T { &mut self[i] }
    fn n(&self) -> usize { self.len() }
}
trait Biggest<T> { fn biggest(&self) -> Option<&T>; }
impl<T: PartialOrd, const N: usize> Biggest<T> for [T; N] {
    fn biggest(&self) -> Option<&T> {
        let mut b: Option<&T> = None;
        for x in self.iter() { if b.map_or(true, |y| x > y) { b = Some(x); } }
        b
    }
}
fn bump<G: Grid<T = i32>>(g: &mut G) { for i in 0..g.n() { *g.cell_mut(i) += 1; } }
fn main() {
    let mut a = [3, 1, 4, 1, 5];
    bump(&mut a);
    let c = a.cell(2);
    println!("{} {:?}", c, a.biggest());
    let r = a.cell_mut(0); *r *= 10;
    println!("{:?}", a);
    let s1 = String::from("pear"); let s2 = String::from("apple");
    let names = [&s1, &s2];
    let big = names.biggest();
    println!("{:?}", big);
    let mut ws = [String::from("a"), String::from("b")];
    ws.cell_mut(1).push('!');
    let w: &String = ws.cell(1);
    println!("{} {}", w, ws.n());
    let mut refs = [&mut a[0], &mut 99];
    **refs.cell_mut(1) += 1;
    println!("{}", refs.cell(1));
}
