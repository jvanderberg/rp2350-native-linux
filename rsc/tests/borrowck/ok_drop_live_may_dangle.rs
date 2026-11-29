//@ milestone: M5
//@ expect: accept
// Drop-liveness: Vec and Box are #[may_dangle] over T, so a `&mut` inside them
// needn't outlive their drop (rustc accepts the assignments).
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
    let mut v = Vec::new();
    v.push(&mut x);
    x = 2;
}

fn case1() {
    let mut x = 1;
    let b = Box::new(&mut x);
    x = 2;
}

fn case2() {
    let mut x = 1;
    let mut v: Vec<&mut i32> = Vec::new();
    v.push(&mut x);
    drop(v);
    x = 2;
}

fn main() {
    case0();
    case1();
    case2();
}
