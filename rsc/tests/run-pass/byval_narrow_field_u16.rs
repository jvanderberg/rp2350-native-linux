//@ milestone: M2
// A narrow field (u16) of an aggregate passed or returned by value, read
// where it arrives: the copy brings the aggregate's padding along (here,
// stack garbage), so the field must be extended where it is read. In
// registers, on the stack, split between the two, and returned in
// registers. (Found by the fuzzer: harness/fuzz/found/wrong-output-byval-narrow-field.)
struct S {
    c: (u16, i32),
    a: i32,
}
fn f(s: S) -> i64 {
    (s.c.0 as i64) * 3
}
// on the stack: the registers are full
fn g(x: i64, y: i64, s: S) -> i64 {
    x + y + (s.c.0 as i64)
}
// split: the first word in r3, the rest on the stack
fn k(x: i64, y: i32, s: S) -> i64 {
    x + y as i64 + (s.c.0 as i64)
}
fn set(s: &mut S, v: u16) {
    s.c.0 = v;
}
fn dirty(x: u32) -> u32 {
    let a = [x; 64];
    a[(x % 64) as usize]
}
// returned in registers (two words), the field alone in its word
struct P {
    b: u16,
    x: i32,
}
fn setp(p: &mut P, v: u16) {
    p.b = v;
}
fn mk(v: u16) -> P {
    let mut p = P { b: 0, x: 7 };
    setp(&mut p, v);
    p
}
fn h(v: u16) {
    let mut s = S { c: (0, 5), a: 1 };
    set(&mut s, v);
    println!("{}", f(s));
    let mut s = S { c: (0, 5), a: 1 };
    set(&mut s, v);
    println!("{}", g(1, 2, s));
    let mut s = S { c: (0, 5), a: 1 };
    set(&mut s, v);
    println!("{}", k(1, 2, s));
    let p = mk(v);
    println!("{} {}", p.b as i64 + 1, p.x);
}
fn main() {
    dirty(0xffff_ffff);
    h(9);
    dirty(0xffff_ffff);
    h(60000);
}
