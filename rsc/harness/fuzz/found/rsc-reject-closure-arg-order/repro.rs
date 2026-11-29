// rsc-reject (sema): an unannotated closure parameter whose type comes from a later
// argument is still `_` when the closure body is checked. rustc checks closure arguments
// after the others (so A = S, u8 here); rsc checks them in order. A binary operator with
// a typed operand (`c + 1u8`) works; a field, index, method or cast doesn't, and a cast
// fixes the parameter to the cast's type. on_ref(&s, |c| c.f1), closure last, works.
//   line 20:  error[E0282]: no field `f1` on type `_`
//   line 21:  error[E0308]: mismatched types: expected `i64`, found `u8`
fn call1<A, R, F: Fn(A) -> R>(f: F, a: A) -> R {
    f(a)
}

#[derive(Clone, Copy)]
struct S {
    f0: u8,
    f1: i32,
}

fn main() {
    let s = S { f0: 1, f1: 2 };
    println!("{}", call1(|c| c.f1, s));
    println!("{}", call1(|p| p as i64 + 1, 3u8));
}
