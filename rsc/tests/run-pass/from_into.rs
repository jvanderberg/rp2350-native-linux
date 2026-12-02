//@ milestone: M5
// From and Into (std::convert, compiler-bound): Into is From's blanket
// impl, From is reflexive and compiler-known for core's lossless scalar
// conversions (rs.from.N, a cast); user impls beside them (two for one
// type, selected by the argument). `?` converts the error with From::from.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Meters(f64);
impl From<f64> for Meters {
    fn from(v: f64) -> Meters {
        Meters(v)
    }
}
impl From<u8> for Meters {
    fn from(v: u8) -> Meters {
        Meters(v as f64)
    }
}
#[derive(Debug)]
enum Num {
    Small(u8),
    Big(u64),
}
impl From<u8> for Num {
    fn from(v: u8) -> Num {
        Num::Small(v)
    }
}
impl From<u64> for Num {
    fn from(v: u64) -> Num {
        Num::Big(v)
    }
}
fn total<T: Into<f64> + Copy>(xs: [T; 3]) -> f64 {
    let mut s = 0.0;
    let mut i = 0;
    while i < 3 {
        s += xs[i].into();
        i += 1;
    }
    s
}
fn conv<A, B: From<A>>(a: A) -> B {
    B::from(a)
}
fn main() {
    let a: u32 = 200u8.into();
    let b = u64::from(70000u32);
    let c = i64::from(-5i32);
    let d: i16 = u8::MAX.into();
    let e = f64::from(1.5f32);
    let f: f64 = 7i32.into();
    let g = u32::from('A');
    let h = char::from(66u8);
    let i = usize::from(300u16);
    let j = i32::from(true);
    println!("{} {} {} {} {} {} {} {} {} {}", a, b, c, d, e, f, g, h, i, j);
    let m: Meters = 2.5.into();
    let n = Meters::from(3u8);
    let o: Meters = Meters::from(m);
    println!("{:?} {:?} {:?} {}", m, n, o, m == o);
    let p: Num = 5u8.into();
    let q: Num = Num::from(9u64);
    println!("{:?} {:?}", p, q);
    println!("{} {}", total([1u8, 2, 3]), total([0.5f32, 0.25, 0.25]));
    let r: i64 = conv(3u16);
    let s: Meters = conv(1.0);
    println!("{} {:?}", r, s);
    main2();
}

#[derive(Debug)]
enum AppErr {
    Parse(u8),
    Io(&'static str),
}
impl From<u8> for AppErr {
    fn from(c: u8) -> AppErr {
        AppErr::Parse(c)
    }
}
impl From<&'static str> for AppErr {
    fn from(s: &'static str) -> AppErr {
        AppErr::Io(s)
    }
}
fn digit(c: u8) -> Result<u32, u8> {
    if c >= b'0' && c <= b'9' { Ok((c - b'0') as u32) } else { Err(c) }
}
fn open(ok: bool) -> Result<u32, &'static str> {
    if ok { Ok(10) } else { Err("closed") }
}
fn run(c: u8, ok: bool) -> Result<u32, AppErr> {
    let d = digit(c)?;
    let base = open(ok)?;
    Ok(base + d)
}
fn wide(x: Result<u8, u16>) -> Result<u8, u64> {
    Ok(x?)
}
fn main2() {
    println!("{:?} {:?} {:?}", run(b'7', true), run(b'x', true), run(b'1', false));
    println!("{:?} {:?}", wide(Ok(3)), wide(Err(500)));
}
