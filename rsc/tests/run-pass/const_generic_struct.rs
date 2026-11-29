//@ milestone: M5
// Generic structs in consts and statics: the literal's arguments come
// from the declared type, nested too (fuzz: bug 7).
#[derive(Clone, Copy)]
struct Pair<T> {
    a: T,
    b: T,
}

struct Wrap<T> {
    inner: Pair<T>,
    tag: u8,
}

const C: Pair<i64> = Pair { a: 1, b: 2 };
const D: Pair<u8> = Pair::<u8> { a: 200, b: 50 };
static S: Pair<i16> = Pair { a: -3, b: 4 };
const O: Option<Pair<u8>> = Some(Pair { a: 7, b: 8 });
const N: Option<Pair<u32>> = None;
const ARR: [Pair<u16>; 2] = [Pair { a: 1, b: 2 }, Pair { a: 3, b: 4 }];
const W: Wrap<i32> = Wrap { inner: Pair { a: -1, b: 1 }, tag: 9 };
const T: (Pair<bool>, u8) = (Pair { a: true, b: false }, 5);
const F: i64 = C.a + C.b;

fn main() {
    println!("{}", C.a + C.b);
    println!("{} {}", D.a as u32 + D.b as u32, S.a + S.b);
    match O {
        Some(p) => println!("{} {}", p.a, p.b),
        None => println!("none"),
    }
    println!("{}", N.is_none());
    println!("{} {}", ARR[0].a + ARR[1].a, ARR[1].b);
    println!("{} {} {}", W.inner.a, W.inner.b, W.tag);
    println!("{} {} {}", T.0.a, T.0.b, T.1);
    println!("{}", F);
    let local = Pair { a: 10i64, b: C.b };
    println!("{}", local.a + local.b);
}
