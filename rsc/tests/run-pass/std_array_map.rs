//@ milestone: M6
// G158: [T; N]::map (g3-gaps d01): Copy and non-Copy elements, a path as
// the closure, f once per element in order, each input moved in once and
// dropped once, an empty array, a ZST result, nested maps.
use std::cell::Cell;

struct D<'a>(u32, &'a Cell<u32>);
impl<'a> Drop for D<'a> {
    fn drop(&mut self) {
        self.1.set(self.1.get() + 1);
    }
}

fn main() {
    let sq = [1, 2, 3].map(|x| x * x);
    let names = ["a", "b"].map(String::from);
    println!("{:?} {:?}", sq, names);

    let lens: [usize; 2] = names.clone().map(|s| s.len() + 1);
    let up = names.map(|mut s| {
        s.push('!');
        s
    });
    println!("{:?} {:?}", lens, up);

    let mut seen = Vec::new();
    let r = [5u8, 6, 7, 8].map(|x| {
        seen.push(x);
        x as u32 * 100
    });
    println!("{:?} {:?}", r, seen);

    let drops = Cell::new(0);
    let ds = [D(1, &drops), D(2, &drops), D(3, &drops)];
    let vals = ds.map(|d| d.0 * 10);
    println!("{:?} drops {}", vals, drops.get());

    let e: [u16; 0] = [];
    let z = e.map(|x| x as u64);
    println!("{:?} {}", z, z.len());

    let units = [1, 2, 3].map(|_| ());
    println!("{:?}", units);

    let grid = [[1, 2], [3, 4]].map(|row| row.map(|x| x * 2));
    println!("{:?}", grid);

    let opt = [Some(1), None, Some(3)].map(|o| o.unwrap_or(0));
    println!("{:?}", opt);
}
