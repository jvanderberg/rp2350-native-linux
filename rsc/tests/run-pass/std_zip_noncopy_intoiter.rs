//@ milestone: M6
//@ std-lite: oracle-only
// G125: vec::IntoIter is TrustedRandomAccessNoCoerce only for Copy items
// (core's NonDrop), so with a non-Copy item (a Drop type, a String) as
// Zip's longer side, count, last and fold take core's general path: one
// extra pull from the longer side, its map run. A Copy item goes by index
// (no extra pull).
#[derive(Debug)]
struct D(u32);

impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn main() {
    let v: Vec<D> = (1..6).map(|i| D(i)).collect();
    let n = v.into_iter().skip(1).map(|d| { println!("m {}", d.0); d.0 }).zip(10u32..12).map(|(a, b)| a + b).count();
    println!("n {}", n);
    let w = vec![String::from("a"), String::from("b"), String::from("c")];
    let l = w.into_iter().map(|s| { println!("s {}", s); s }).zip(0..2).last();
    println!("{:?}", l);
    let c = vec![1u8, 2, 3, 4].into_iter().map(|x| { println!("c {}", x); x }).zip(0..2).fold(0, |a, (x, y)| a + x as i32 + y);
    println!("{}", c);
}
