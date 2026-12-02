//@ milestone: M5
// PartialOrd and Ord: std::cmp's traits. `<` on scalars is built in; on
// other types it calls PartialOrd::lt (le, gt, ge): a user impl, or the
// default over the compiler-known partial_cmp. Tuples, arrays, slices and
// str compare lexicographically; derived structs field by field; derived
// enums by discriminant, then fields; a float NaN makes partial_cmp None.
use std::cmp::Ordering;

#[derive(PartialEq, Eq, PartialOrd, Ord, Debug, Clone, Copy)]
enum Suit {
    Clubs,
    Hearts = 5,
    Spades = 3,
}

#[derive(PartialEq, PartialOrd, Debug)]
struct P {
    a: u8,
    b: f64,
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Sh {
    Dot,
    C(u32),
    R { w: u16, h: u16 },
}

// a user impl: by length only, and an overridden `lt`
struct Len(&'static str);
impl PartialEq for Len {
    fn eq(&self, o: &Len) -> bool {
        self.0.len() == o.0.len()
    }
}
impl PartialOrd for Len {
    fn partial_cmp(&self, o: &Len) -> Option<Ordering> {
        self.0.len().partial_cmp(&o.0.len())
    }
    fn lt(&self, o: &Len) -> bool {
        println!("Len::lt");
        self.0.len() < o.0.len()
    }
}

// a derived type holding the user one
#[derive(PartialEq, PartialOrd)]
struct Named {
    rank: u8,
    name: Len,
}

// cross-type
struct Cm(u32);
struct In(u32);
impl PartialEq<In> for Cm {
    fn eq(&self, o: &In) -> bool {
        self.0 * 254 == o.0 * 100
    }
}
impl PartialOrd<In> for Cm {
    fn partial_cmp(&self, o: &In) -> Option<Ordering> {
        (self.0 * 100).partial_cmp(&(o.0 * 254))
    }
}

fn largest<T: PartialOrd + Copy>(xs: &[T]) -> T {
    let mut m = xs[0];
    for i in 1..xs.len() {
        if xs[i] > m {
            m = xs[i];
        }
    }
    m
}

fn sort<T: Ord>(v: &mut Vec<T>) {
    let n = v.len();
    for i in 0..n {
        for j in 0..n - 1 - i {
            if v[j].cmp(&v[j + 1]) == Ordering::Greater {
                v.swap(j, j + 1);
            }
        }
    }
}

fn describe(o: Ordering) -> &'static str {
    match o {
        Ordering::Less => "less",
        Ordering::Equal => "equal",
        Ordering::Greater => "greater",
    }
}

fn main() {
    println!("{} {} {}", (1, 2) < (1, 3), (2, 'a') <= (1, 'z'), ("b", 1) > ("a", 9));
    println!("{:?} {:?} {:?}", 3.cmp(&4), 2.5f64.partial_cmp(&1.0), f32::NAN.partial_cmp(&1.0));
    println!("{} {} {}", 3i32.max(9), 7u8.min(2), 5.clamp(1, 3));
    println!("{:?} {} {:?}", Suit::Hearts.cmp(&Suit::Spades), Suit::Clubs < Suit::Spades, Suit::Spades.max(Suit::Hearts));
    let x = P { a: 1, b: f64::NAN };
    let y = P { a: 1, b: 2.0 };
    println!("{:?} {} {} {}", x.partial_cmp(&y), x < y, x >= y, x == x);
    println!("{:?} {:?}", P { a: 0, b: 9.0 }.partial_cmp(&y), P { a: 1, b: 2.0 }.partial_cmp(&y));
    println!("{} {} {} {}", "abc" < "abd", "ab" < "a", "" <= "", "Z" < "a");
    println!("{:?} {:?}", Sh::C(3).cmp(&Sh::R { w: 0, h: 0 }), Sh::R { w: 1, h: 5 }.cmp(&Sh::R { w: 1, h: 2 }));
    println!("{} {}", [1, 2, 3] < [1, 2, 4], [[1u8; 2]; 2] >= [[1, 1], [1, 2]]);
    let a: &[u8] = &[1, 2];
    let b: &[u8] = &[1, 2, 0];
    println!("{} {:?} {:?}", a < b, a.cmp(b), b.partial_cmp(a));
    println!("{}", std::cmp::max(Sh::Dot, Sh::C(0)) == Sh::C(0));
    println!("{:?} {:?}", std::cmp::min(Sh::C(2), Sh::C(1)), Ordering::Less.reverse());
    println!("{} {}", Some(3) < Some(4), None < Some(0));
    println!("{:?}", Some(1).cmp(&None));
    let r: Result<u8, u8> = Ok(9);
    println!("{}", r < Err(0));
    println!("{} {}", Len("abc") < Len("de"), Len("a") >= Len("b"));
    let n1 = Named { rank: 1, name: Len("xyz") };
    let n2 = Named { rank: 1, name: Len("q") };
    println!("{} {:?}", n1 > n2, n1.partial_cmp(&n2));
    println!("{} {}", Cm(254) > In(99), Cm(254) <= In(100));
    println!("{} {} {}", largest(&[3, 9, 2]), largest(&[1.5, -2.0]), largest(&['x', 'b']));
    let mut v = vec![Sh::C(9), Sh::Dot, Sh::R { w: 1, h: 1 }, Sh::C(2)];
    sort(&mut v);
    println!("{:?}", v);
    let mut w = vec![(2, 'b'), (1, 'z'), (2, 'a')];
    sort(&mut w);
    println!("{:?}", w);
    println!("{} {}", describe(1.cmp(&1)), describe('b'.cmp(&'a')));
    println!("{:?} {:?}", 1.cmp(&1).then(Ordering::Less), 2.cmp(&1).then(Ordering::Less));
    println!("{} {} {}", Ordering::Less < Ordering::Greater, Ordering::Equal.is_le(), Ordering::Greater.is_lt());
    let (p, q) = (&(1, 2), &(1, 1));
    println!("{} {}", p > q, *p < *q);
    println!("{}", (1.0, 2) < (f64::NAN, 3));
}
