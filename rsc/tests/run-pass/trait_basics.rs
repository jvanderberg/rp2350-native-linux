//@ milestone: M5
use std::fmt;

trait Shape {
    fn area(&self) -> u32;
    fn name(&self) -> &str {
        "shape"
    }
    fn describe(&self) -> u32 {
        self.area() * 10
    }
}

struct Sq(u32);
struct Rect {
    w: u32,
    h: u32,
}

impl Shape for Sq {
    fn area(&self) -> u32 {
        self.0 * self.0
    }
    fn name(&self) -> &str {
        "square"
    }
}

impl Shape for Rect {
    fn area(&self) -> u32 {
        self.w * self.h
    }
}

fn total<T: Shape>(xs: &[T]) -> u32 {
    let mut t = 0;
    for i in 0..xs.len() {
        t += xs[i].area();
    }
    t
}

fn show<S>(s: &S) -> u32
where
    S: Shape,
{
    println!("{} {}", s.name(), s.area());
    s.describe()
}

trait Zero {
    fn zero() -> Self;
}
impl Zero for i32 {
    fn zero() -> i32 { 0 }
}
impl Zero for u8 {
    fn zero() -> Self { 0 }
}

fn zeros<T: Zero>() -> (T, T) {
    (T::zero(), Zero::zero())
}

struct W<T>(T);

impl<T: fmt::Display> fmt::Display for W<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "[{}]", self.0)
    }
}

fn print_both<T: fmt::Display + fmt::Debug>(x: T) {
    println!("{} {:?}", x, x);
}

trait Named: Shape {
    fn tag(&self) -> u32 {
        self.area() + 1
    }
}
impl Named for Sq {}

fn tagged<T: Named>(x: &T) -> u32 {
    x.tag() + x.area()
}

trait Conv<T> {
    fn conv(&self) -> T;
}
impl Conv<u64> for u8 {
    fn conv(&self) -> u64 { *self as u64 * 1000 }
}
impl Conv<bool> for u8 {
    fn conv(&self) -> bool { *self != 0 }
}

fn main() {
    let s = Sq(3);
    let r = Rect { w: 2, h: 5 };
    println!("{} {}", s.area(), r.area());
    println!("{} {}", s.name(), r.name());
    println!("{}", total(&[Sq(1), Sq(2)]));
    println!("{}", show(&s) + show(&r));
    println!("{}", Shape::area(&r) + Sq::area(&s));
    let z: (i32, i32) = zeros();
    let y = zeros::<u8>();
    println!("{} {} {} {}", z.0, z.1, y.0, y.1);
    println!("{} {}", W(5), W("x"));
    println!("{}", W(W(1.5)));
    print_both(7u16);
    print_both("s");
    println!("{}", tagged(&s));
    let big: u64 = 7u8.conv();
    let b: bool = 0u8.conv();
    println!("{} {}", big, b);
}
