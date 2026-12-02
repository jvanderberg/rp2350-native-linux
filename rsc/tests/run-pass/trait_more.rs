//@ milestone: M5
// Traits: generic impls, impls for tuples and references, trait methods
// with their own parameters, fn pointers to generic and trait fns,
// Display forwarding with a spec, derived Debug of generic types.
use std::fmt;

trait Area {
    fn area(&self) -> u32;
    fn twice(&self) -> u32 {
        self.area() * 2
    }
    fn scaled<U: Area>(&self, other: &U) -> u32 {
        self.area() * other.area()
    }
}

struct Sq(u32);
impl Area for Sq {
    fn area(&self) -> u32 {
        self.0 * self.0
    }
}

impl Area for u32 {
    fn area(&self) -> u32 {
        *self
    }
}

struct Wrap<T>(T);
impl<T: Area> Area for Wrap<T> {
    fn area(&self) -> u32 {
        self.0.area() + 1
    }
}

impl<A: Area, B: Area> Area for (A, B) {
    fn area(&self) -> u32 {
        self.0.area() + self.1.area()
    }
}

impl<'a, T: Area> Area for &'a T {
    fn area(&self) -> u32 {
        (**self).area() * 100
    }
}

fn sum_area<T: Area>(xs: &[T]) -> u32 {
    let mut t = 0;
    for i in 0..xs.len() {
        t += xs[i].twice();
    }
    t
}

fn id<T>(x: T) -> T {
    x
}

fn via_ptr<T: Area>(x: T) -> u32 {
    let f: fn(T) -> T = id;
    let g: fn(&T) -> u32 = T::area;
    g(&f(x))
}

trait Make {
    fn make(n: u32) -> Self;
    fn pair(n: u32) -> (Self, Self)
    where
        Self: Sized,
    {
        (Self::make(n), Self::make(n + 1))
    }
}

impl Make for Sq {
    fn make(n: u32) -> Sq {
        Sq(n)
    }
}

impl Make for u32 {
    fn make(n: u32) -> u32 {
        n * 7
    }
}

fn build<T: Make + Area>(n: u32) -> u32 {
    let (a, b) = T::pair(n);
    a.area() + b.area()
}

struct Meters(f64);
impl fmt::Display for Meters {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.0.fmt(f)?;
        f.write_str(" m")
    }
}

#[derive(Debug)]
struct Pt<T> {
    x: T,
    y: T,
}

#[derive(Debug)]
enum Either<A, B> {
    L(A),
    R(B),
}

fn dbg_all<T: fmt::Debug>(xs: &[T]) {
    for i in 0..xs.len() {
        println!("{:?}", xs[i]);
    }
}

struct Tagged<T> {
    tag: &'static str,
    v: T,
}

impl<T: fmt::Display> fmt::Display for Tagged<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}={}", self.tag, self.v)
    }
}

impl<T: fmt::Debug> fmt::Debug for Tagged<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Tagged({:?})", self.v)
    }
}

fn main() {
    println!("{}", Sq(3).twice());
    println!("{}", Wrap(Sq(2)).area());
    println!("{}", Wrap(Wrap(5u32)).twice());
    println!("{}", (Sq(1), 10u32).area());
    println!("{}", (&Sq(2)).area());
    println!("{}", sum_area(&[Sq(1), Sq(2), Sq(3)]));
    println!("{}", sum_area(&[(1u32, Sq(1))]));
    println!("{}", Sq(2).scaled(&Wrap(3u32)));
    println!("{}", via_ptr(Sq(4)));
    println!("{}", via_ptr(Wrap(1u32)));
    println!("{}", build::<Sq>(2));
    println!("{}", build::<u32>(1));
    println!("[{}] [{:>8.2}]", Meters(1.5), Meters(2.25));
    println!("{:?}", Pt { x: 1, y: 2 });
    println!("{:?}", Pt { x: "a", y: "b" });
    let e: Either<u8, bool> = Either::R(true);
    println!("{:?}", e);
    dbg_all(&[Either::L::<i32, char>(3), Either::R('z')]);
    dbg_all(&[Pt { x: 1.5, y: 0.5 }]);
    let t = Tagged { tag: "n", v: 42 };
    println!("{} {:?}", t, t);
    println!("{}", Tagged { tag: "w", v: Tagged { tag: "in", v: 'c' } });
}
