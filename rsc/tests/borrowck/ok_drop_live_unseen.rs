//@ milestone: M5
//@ expect: accept
// Drop-liveness: drops that can't see the borrow (a reference beside a Drop
// field, a Drop value moved or forgotten, a generic struct of a reference,
// a block's value dropped already).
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
    let s = S { r: &mut x, d: D(1) };
    x = 2;
}

fn case1() {
    let mut x = 1;
    let w = W(&mut x);
    drop(w);
    x = 2;
}

fn case2() {
    let mut x = 1;
    let g = G { t: &mut x };
    x = 2;
}

fn case3() {
    let mut x = 1;
    let t = (D(1), &mut x);
    x = 2;
}

fn case4() {
    let mut x = 1;
    let mut y = 5;
    {
        let w = W(&mut y);
    }
    y = 6;
    x = 2;
}

fn case5() {
    let mut x = 1;
    let o: Option<W> = None;
    x = 2;
    drop(o);
}

fn case6() {
    let mut x = 1;
    let w = W(&mut x);
    std::mem::forget(w);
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
