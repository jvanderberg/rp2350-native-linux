//@ milestone: M5
//@ expect: E0506
// Drop-liveness when the value is maybe there at its drop: moved on one
// branch, initialized on one branch, or partly moved (the rest still
// dropped, by the whole type's rules, as rustc).
struct W<'a>(&'a mut i32);
impl<'a> Drop for W<'a> {
    fn drop(&mut self) {}
}
struct D(u32);
impl Drop for D {
    fn drop(&mut self) {}
}
struct S<'a> {
    r: &'a mut i32,
    d: D,
}
struct G<T> {
    t: T,
}
struct H<'a> {
    w: W<'a>,
    n: u32,
}
fn c() -> bool {
    true
}
fn take<T>(_t: T) {}

fn case0() {
    let mut x = 1;
    let w = W(&mut x);
    if c() {
        drop(w);
    }
    x = 2;
}

fn case1() {
    let mut x = 1;
    let w;
    if c() {
        w = W(&mut x);
    }
    x = 2;
}

fn case2() {
    let mut x = 1;
    let h = H { w: W(&mut x), n: 1 };
    take(h.w);
    x = 2;
}

fn main() {
    case0();
    case1();
    case2();
}
