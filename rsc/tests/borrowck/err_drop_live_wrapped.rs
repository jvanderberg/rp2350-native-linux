//@ milestone: M5
//@ expect: E0506
// Drop-liveness: a value whose drop sees the borrow (W's Drop impl), held
// directly or in a Box, Vec, Option, generic struct, struct, tuple or
// array: assigning x before it is dropped is E0506.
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
    let b = Box::new(W(&mut x));
    x = 2;
}

fn case1() {
    let mut x = 1;
    let mut v = Vec::new();
    v.push(W(&mut x));
    x = 2;
}

fn case2() {
    let mut x = 1;
    let o = Some(W(&mut x));
    x = 2;
}

fn case3() {
    let mut x = 1;
    let g = G { t: W(&mut x) };
    x = 2;
}

fn case4() {
    let mut x = 1;
    let h = H { w: W(&mut x), n: 1 };
    x = 2;
}

fn case5() {
    let mut x = 1;
    let t = (W(&mut x), 1);
    x = 2;
}

fn case6() {
    let mut x = 1;
    let a = [W(&mut x)];
    x = 2;
}

fn main() {
    case0();
    case1();
    case2();
    case3();
    case4();
    case5();
    case6();
}
