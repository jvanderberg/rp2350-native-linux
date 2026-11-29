// A narrow field (u8, i8, u16) of an aggregate passed by value is read
// without zero/sign extension: the caller copies the aggregate with its
// padding, so garbage reaches the value. rustc: 27; rsc: -741 (i8),
// 12884901147 (u8), 12884705307 (u16). In registers and on the stack.
struct S {
    c: (i8, i32),
    a: i32,
}
fn f(s: S) -> i64 {
    (s.c.0 as i64) * 3
}
fn set(s: &mut S, v: i8) {
    s.c.0 = v;
}
fn dirty(x: u32) -> u32 {
    let a = [x; 64];
    a[(x % 64) as usize]
}
fn h(v: i8) {
    let mut s = S { c: (0, 5), a: 1 };
    set(&mut s, v);
    println!("{}", f(s));
}
fn main() {
    dirty(0xffff_ffff);
    h(9);
}
