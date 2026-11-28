//@ milestone: M3
//@ expect: accept
// Reborrowing through a field of a struct held by `&mut`.
struct Inner {
    v: i32,
}

struct Outer {
    inner: Inner,
    w: i32,
}

fn inc(v: &mut i32) {
    *v += 1;
}

fn work(o: &mut Outer) {
    inc(&mut o.inner.v);
    let i = &mut o.inner;
    i.v += 1;
    inc(&mut o.w);
    inc(&mut i.v);
}

fn main() {
    let mut o = Outer { inner: Inner { v: 0 }, w: 0 };
    work(&mut o);
    println!("{} {}", o.inner.v, o.w);
}
