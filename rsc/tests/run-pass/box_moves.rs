//@ milestone: M5
// Moves out of a Box's contents (M5 step 5b): rustc's built-in Box allows
// `let x = *b;`, a partial move `(*b).f` (the rest still dropped), `*b =
// v` after a move (re-init), a move on one path only, and nested Boxes.
// A Box moved out of is freed (box_free) without dropping its contents
// again; the Drop impls print, so drop order and double drops show.
struct D(u8);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop D{}", self.0);
    }
}
struct P {
    a: D,
    b: D,
}
enum L {
    N(u8, Box<L>),
    E,
}
fn take<T>(b: Box<T>) -> T {
    *b
}
fn len(l: Box<L>) -> u32 {
    match *l {
        L::N(_, next) => 1 + len(next),
        L::E => 0,
    }
}
fn cond(flag: bool) {
    let b = Box::new(D(30));
    if flag {
        let x = *b;
        println!("moved D{}", x.0);
    }
    println!("end cond {}", flag);
}
fn main() {
    // whole
    let b = Box::new(D(1));
    let x = *b;
    println!("moved D{}", x.0);
    // partial: p's field `b` is dropped with the Box, `a` was moved
    {
        let p = Box::new(P { a: D(2), b: D(3) });
        let a = p.a;
        println!("took D{}", a.0);
    }
    println!("p gone");
    // re-init after a move
    let mut r = Box::new(D(4));
    let y = *r;
    *r = D(5);
    println!("moved D{}, now D{}", y.0, r.0);
    // conditional
    cond(true);
    cond(false);
    // nested
    let bb = Box::new(Box::new(D(6)));
    let z = **bb;
    println!("moved D{}", z.0);
    let inner = *Box::new(Box::new(D(7)));
    println!("inner D{}", inner.0);
    // generic, and a moved-out enum's field
    let t = take(Box::new(D(8)));
    println!("took D{}", t.0);
    let l = Box::new(L::N(1, Box::new(L::N(2, Box::new(L::E)))));
    println!("len {}", len(l));
    // a copy read and a borrow move nothing
    let c = Box::new((9u8, D(10)));
    let n = c.0;
    let rd = &c.1;
    println!("{} D{}", n, rd.0);
}
