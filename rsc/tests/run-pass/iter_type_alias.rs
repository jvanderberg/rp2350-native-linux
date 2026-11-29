//@ milestone: M6
// Type aliases (G21), generic ones expanded where they're used: fn
// signatures, struct fields, let annotations, `Alias::new()` and
// `Alias::<u8>::new()`, an alias of an alias (named before it), a `use`
// of one, and `fn main() -> Res<()>`.
use std::fmt;
#[derive(Debug)]
struct MyErr(u8);
type Res<T> = Result<T, MyErr>;
type Pair<A> = (A, A);
type Bytes = Vec<u8>;
type Grid = Vec<Row>;
type Row = Vec<u8>;
mod m {
    pub type Num = u32;
}
use m::Num;
struct S {
    p: Pair<i8>,
    b: Bytes,
}
fn parse(x: u8) -> Res<u8> {
    if x > 9 { Err(MyErr(x)) } else { Ok(x * 2) }
}
fn swap<T: Copy>(p: Pair<T>) -> Pair<T> { (p.1, p.0) }
impl fmt::Display for MyErr {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "bad {}", self.0) }
}
fn main() -> Res<()> {
    let s = S { p: (1, -1), b: Bytes::new() };
    let r: Res<u8> = parse(3);
    println!("{:?} {:?} {:?} {}", s.p, s.b, r, parse(12).unwrap_err());
    println!("{:?}", swap::<u16>((5, 6)));
    let mut g: Grid = Grid::new();
    g.push(Row::new());
    let mut v = Pair::<u8>::default();
    v.0 = 4;
    let n: Num = 7;
    println!("{} {:?} {}", g.len(), v, n);
    let _x = parse(1)?;
    Ok(())
}
