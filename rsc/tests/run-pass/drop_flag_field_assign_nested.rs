//@ milestone: M5
// Nested fields: a field of a field of a Drop value, and a Drop value
// inside a struct without one (its own field and the outer one's).
struct Inner {
    n: u32,
    m: u32,
}
struct D {
    i: Inner,
}
impl Drop for D {
    fn drop(&mut self) {
        println!("drop D {} {}", self.i.n, self.i.m);
    }
}
struct E(u32);
impl Drop for E {
    fn drop(&mut self) {
        println!("drop E {}", self.0);
    }
}
struct W {
    e: E,
    k: u32,
    f: E,
}

fn d(c: bool) {
    let mut v = D { i: Inner { n: 1, m: 2 } };
    v.i.n = 5;
    v.i = Inner { n: 6, m: v.i.m };
    if c {
        drop(v);
    }
    println!("end d");
}

fn w(c: u32) {
    let mut x = W { e: E(1), k: 2, f: E(3) };
    x.k = 4;
    x.e.0 = 5;
    if c == 0 {
        drop(x);
    } else if c == 1 {
        drop(x.f);
    } else if c == 2 {
        x.f.0 = 6;
        drop(x.e);
    }
    println!("end w {}", c);
}

fn main() {
    d(false);
    d(true);
    w(0);
    w(1);
    w(2);
    w(3);
}
