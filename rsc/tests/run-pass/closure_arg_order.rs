//@ milestone: M6
// A closure argument is checked after the call's other arguments (rustc's
// two passes): an unannotated parameter's type comes from a later
// argument (`call1(|c| c.f1, s)`), and a cast in the body doesn't fix it
// wrongly (`|p| p as i64 + 1` with `3u8`).
struct S { f1: u32, f2: String }
fn call1<A, R, F: Fn(A) -> R>(f: F, a: A) -> R { f(a) }
fn call2<A, B, R, F: FnOnce(A, B) -> R>(f: F, a: A, b: B) -> R { f(a, b) }
fn main() {
    let s = S { f1: 7, f2: String::from("two") };
    println!("{}", call1(|c| c.f1, s));
    println!("{}", call1(|p| p as i64 + 1, 3u8));
    println!("{}", call2(|x, y| x.len() + y as usize, String::from("abc"), 4u8));
    let t = S { f1: 1, f2: String::from("x") };
    println!("{}", call1(|r: &S| r.f2.len() as u32 + r.f1, &t));
}
