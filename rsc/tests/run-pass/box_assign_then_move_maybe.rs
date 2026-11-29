//@ milestone: M5
// Fuzz bug 19: `*b = v` (or `b.f = v`) gives a Box's contents a move path
// of their own, then the Box moves on one path only. Nothing was moved
// out of the contents, so the Box is dropped whole, by its flag: the Drop
// impls print, so a double drop or a leak shows.

struct D(u32);

impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

struct P {
    d: D,
    n: u32,
}

fn f(c: bool) -> i32 {
    let mut b: Box<i32> = Box::new(5);
    *b = 7;
    if c {
        let m: Box<i32> = b;
        println!("moved {}", *m);
    }
    0
}

fn g(c: bool, k: u32) -> u32 {
    let mut b = Box::new(P { d: D(k), n: 1 });
    b.n = 2;
    b.d = D(k + 1);
    if c {
        let m = b;
        return m.n + m.d.0;
    }
    println!("end g {}", k);
    0
}

fn h(c: bool, k: u32) {
    let mut b = Box::new(D(k));
    *b = D(k + 1);
    let mut v = Vec::new();
    if c {
        v.push(b);
    }
    println!("len {}", v.len());
}

fn main() {
    println!("{} {}", f(true), f(false));
    println!("{}", g(true, 10));
    println!("{}", g(false, 20));
    h(true, 30);
    h(false, 40);
}
