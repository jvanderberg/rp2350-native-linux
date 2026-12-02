//@ milestone: M6
// from-run (Z): `T::from(arg)` where arg's type is decided inside it, by
// a method whose `where F: Fn(A) -> R` selects pending bounds: From's
// lossless conversions are compiler-known, so the written `From<T> for T`
// is not the only impl and must not be committed to.
struct Holder<F> {
    f: F,
}

impl<F> Holder<F> {
    fn run<A, R>(&self, a: A) -> R
    where
        F: Fn(A) -> R,
    {
        (self.f)(a)
    }
}

// the second shape: a derived `PartialOrd<S>` beside a written
// `PartialOrd<u16>` (and PartialEq's)
#[derive(PartialEq, PartialOrd, Clone, Copy, Debug)]
struct S {
    f0: u16,
}

impl PartialEq<u16> for S {
    fn eq(&self, o: &u16) -> bool {
        self.f0 == *o
    }
}

impl PartialOrd<u16> for S {
    fn partial_cmp(&self, o: &u16) -> Option<std::cmp::Ordering> {
        self.f0.partial_cmp(o)
    }
}

fn main() {
    let h = Holder { f: |c: u8| c as u16 };
    let v: i32 = i32::from({ let r: u16 = h.run(1u8); r });
    let w = u32::from({ h.run(7u8) as u16 });
    let x = u64::from(h.run::<u8, u16>(9));
    let g = Holder { f: |c: u8| c };
    let c = char::from(g.run(b'a'));
    let f = f64::from({ let k: u16 = h.run(3); k });
    let same = i32::from({ let z: i32 = 4; z });
    let lit = i64::from(5);
    println!("{} {} {} {} {} {} {}", v, w, x, c, f, same, lit);
    let s = S { f0: 3 };
    println!("{:?}", s.partial_cmp(&S { f0: { let r: u16 = h.run(1u8); r } }));
    println!("{}", s.eq(&S { f0: h.run(3u8) }));
    println!("{:?} {}", s.partial_cmp(&{ let r: u16 = h.run(5u8); r }), s.eq(&h.run(3u8)));
}
