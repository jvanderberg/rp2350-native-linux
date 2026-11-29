// rsc-reject (borrowck, maybe ir/build's guard lowering): a closure in a match guard that
// two match paths reach (an `|` pattern, or a later arm overlapping the guarded one) is
// rejected; rustc accepts both fns. With the guard reached once (`3..=9 if ..` alone, or
// the closure bound before the match) both are fine.
//   line 17:  error[E0521]: borrowed data escapes outside of function
//   line 24:  error: lifetime may not live long enough
fn call0<R, F: Fn() -> R>(f: F) -> R {
    f()
}

fn need(s: &'static str) -> bool {
    s.len() > 0
}

fn f(a5: &'static str, k: u32) -> bool {
    match k {
        3 | 4 if call0(|| need(a5)) => true,
        _ => false,
    }
}

fn g(a5: &'static str, k: u32) -> &'static str {
    match k {
        3..=9 if call0(|| a5).len() > 0 => "a",
        0..5 => "b",
        _ => "c",
    }
}

fn main() {
    println!("{} {}", f("x", 3), g("y", 4));
}
