//@ milestone: M5
//@ expect: accept
// Lifetimes written on a `let` whose pattern isn't a plain binding (`_`,
// tuple, `ref` and nested tuple patterns): the place's type is a subtype of
// the type written.
struct Cell<'a> {
    r: &'a u32,
}

fn wild<'a>(x: &'a u32, c: Cell<'static>) -> &'a u32 {
    // a `Cell<'static>` is a `Cell<'a>`
    let _: Cell<'a> = c;
    let _: &'a u32 = c.r;
    let _: &'a u32 = x;
    x
}

fn tuple<'a>(x: &'a u32, y: &'static u32) -> (&'a u32, u32) {
    let (a, b): (&'a u32, u32) = (y, *x);
    let (ref p, q): (&'a u32, &'a u32) = (x, y);
    let r: &&'a u32 = p;
    if b > 0 { (a, **r + *q) } else { (*p, 0) }
}

fn shorter<'a, 'b: 'a>(x: &'b u32) -> &'a u32 {
    let ((s, _), _t): ((&'a u32, u8), ()) = ((x, 1), ());
    s
}

fn main() {
    let v = 5;
    let c = Cell { r: &7 };
    println!("{}", wild(&v, c));
    println!("{:?}", tuple(&v, &3));
    println!("{}", shorter(&v));
}
