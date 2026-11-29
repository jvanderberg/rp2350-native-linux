//@ milestone: M6
// Fuzz B: a generic call's result called in place, `keep(c)(1)`; the
// inner call's callee isn't the outer one's (Z's rsc-reject-keep-call).
fn keep<A, R, F: Fn(A) -> R>(f: F) -> F {
    f
}
fn pick(b: bool) -> fn(i32) -> i32 {
    fn inc(x: i32) -> i32 { x + 1 }
    fn dbl(x: i32) -> i32 { x * 2 }
    if b { inc } else { dbl }
}
fn main() {
    println!("{}", keep(|x: i64| x * 3)(1));
    println!("{} {}", pick(true)(5), (pick(false))(5));
    let mk = |a: i32| move |b: i32| a + b;
    println!("{}", mk(5)(6));
}
