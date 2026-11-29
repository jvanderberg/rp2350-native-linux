//@ milestone: M5
// Default (std::default, compiler-bound): compiler-known for the scalars
// (zero, false, '\0'), `&str`, Option (None), tuples and arrays of Default
// and `#[derive(Default)]` ADTs (a struct of its fields' defaults, an
// enum's `#[default]` variant): `rs.default.N`. A user impl, `T::default()`
// under a bound, `Default::default()` from the expected type, `<T as
// Default>::default()`, `<T>::default()`.
#[derive(Default, Debug, Clone, PartialEq)]
struct P {
    x: i32,
    y: f64,
    on: bool,
    c: char,
    name: &'static str,
    t: (u8, i64),
    a: [u16; 3],
    o: Option<u8>,
}
#[derive(Default, Debug)]
enum Mode {
    Fast,
    #[default]
    Slow,
    Custom(u8),
}
#[derive(Default, Debug)]
struct Outer {
    p: P,
    m: Mode,
    w: Wrap<u32>,
    k: K,
}
#[derive(Default, Debug)]
struct Wrap<T>(T, Option<T>);
#[derive(Debug)]
struct K(u8);
impl Default for K {
    fn default() -> K {
        K(42)
    }
}
#[derive(Default, Debug)]
struct Unit;
fn make<T: Default>() -> T {
    T::default()
}
fn main() {
    let p = P::default();
    println!("{:?}", p);
    let q: P = Default::default();
    println!("{}", p == q);
    println!("{:?} {:?}", Mode::default(), Outer::default());
    let n: u8 = make();
    let s: &str = make();
    let t: (bool, char) = make();
    println!("{} {:?} {:?} {:?} {:?}", n, s, t, make::<Wrap<i8>>(), Unit::default());
    println!("{} {} {:?}", u64::default(), <i16 as Default>::default(), <Option<K>>::default());
    let k = K::default();
    let z: u32 = std::default::Default::default();
    println!("{} {:?}", z, <[Option<K>; 2]>::default());
    let _ = (Mode::Fast, Mode::Custom(1), k.0);
    let o = Outer::default();
    let _ = (o.p, o.m, o.w, o.k);
}
