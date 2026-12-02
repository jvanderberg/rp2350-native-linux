//@ milestone: M5
//@ expect: accept
// A static is a place (`*&STATIC`), so a borrow of it or of a field is
// `&'static`, not a temporary's borrow (once a false E0716).
struct Bar {
    a: u32,
    t: (u8, &'static str),
}

static BAR: Bar = Bar { a: 1, t: (2, "x") };
static ARR: [u16; 3] = [1, 2, 3];

fn keep(_: &'static u32) {}

fn first() -> &'static u16 {
    &ARR[0]
}

fn main() {
    let s: &'static u32 = &BAR.a;
    keep(&BAR.a);
    let b: &'static Bar = &BAR;
    let n: &'static u8 = &b.t.0;
    let sl: &'static [u16] = &ARR[1..];
    println!("{} {} {} {}", s, n, first(), sl.len());
}
