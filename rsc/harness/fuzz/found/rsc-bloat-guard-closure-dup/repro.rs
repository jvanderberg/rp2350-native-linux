// rsc-bloat (sema / ir build's match lowering): a guard is built once per match path that
// reaches it, so with 8 later arms overlapping the guarded one, f has 17 copies of the
// guard's closure body (rs.f.closure, .3, ..: 2n+1 closure fns; call0 has one instance)
// and f is 362 B where n = 1 gives 74 B. Plain guards grow the same
// way without the closures (`p % 3 == 0`: 98 B -> 508 B); rustc builds a guard once. In
// the fuzz program (min.rs) nested guards multiply it: rs.f0 is 20 KB for 1.6 KB of source.
fn call0<R, F: Fn() -> R>(f: F) -> R {
    f()
}

fn f(k: u32) -> u32 {
    match k {
        p @ 0..=99 if call0(|| p % 3) == 0 => 0,
        3..=53 => 1,
        6..=56 => 2,
        9..=59 => 3,
        12..=62 => 4,
        15..=65 => 5,
        18..=68 => 6,
        21..=71 => 7,
        24..=74 => 8,
        _ => 9,
    }
}

fn main() {
    println!("{}", f(4));
}
