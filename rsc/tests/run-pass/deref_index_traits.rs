//@ milestone: M5
// Deref/DerefMut and Index/IndexMut (std::ops): autoderef through a user
// Deref for methods and fields, `*w`, deref coercion at a call, a mutable
// use calling deref_mut, user Index with a tuple index and an unsized
// Output, `g[i] = v` and `g[i] += v` through index_mut, and generic bounds
// (`T: Deref<Target = Meters>`, `I: Index<usize>` with `I::Output`).
use std::ops::{Deref, DerefMut, Index, IndexMut};

struct Meters(u32);
impl Meters {
    fn double(&self) -> u32 { self.0 * 2 }
    fn bump(&mut self) { self.0 += 1; }
}

struct Wrap { inner: Meters, reads: u32 }
impl Deref for Wrap {
    type Target = Meters;
    fn deref(&self) -> &Meters { &self.inner }
}
impl DerefMut for Wrap {
    fn deref_mut(&mut self) -> &mut Meters {
        self.reads += 1;
        &mut self.inner
    }
}

struct Grid { w: usize, cells: [u8; 6] }
impl Index<(usize, usize)> for Grid {
    type Output = u8;
    fn index(&self, rc: (usize, usize)) -> &u8 { &self.cells[rc.0 * self.w + rc.1] }
}
impl IndexMut<(usize, usize)> for Grid {
    fn index_mut(&mut self, rc: (usize, usize)) -> &mut u8 { &mut self.cells[rc.0 * self.w + rc.1] }
}

struct Names([&'static str; 3]);
impl Index<usize> for Names {
    type Output = str;
    fn index(&self, i: usize) -> &str { self.0[i] }
}

fn show(m: &Meters) -> u32 { m.0 }
fn get<T: Deref<Target = Meters>>(t: &T) -> u32 { t.double() + (**t).0 }
fn first<I: Index<usize>>(x: &I) -> &I::Output { &x[0] }

fn main() {
    let mut w = Wrap { inner: Meters(5), reads: 0 };
    println!("{} {} {}", w.double(), (*w).0, show(&w));
    w.bump();
    (*w).0 += 10;
    w.0 = w.0 * 2;
    println!("{} {}", w.inner.0, w.reads);
    println!("{}", get(&w));
    let mut g = Grid { w: 3, cells: [0; 6] };
    g[(1, 2)] = 7;
    g[(0, 1)] += 2;
    println!("{} {} {:?}", g[(1, 2)], g[(0, 1)], g.cells);
    let n = Names(["a", "bc", "def"]);
    println!("{} {} {}", &n[2], n[1].len(), first(&n));
}
