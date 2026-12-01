//@ milestone: M6
// G168: `cfg!(pred)` folds to a bool literal in the parser, with the
// predicate `#[cfg]` uses (the board's target): any/all/not, a feature,
// test, a false 64-bit width, in a let, a const and an `if`
const DBG: bool = cfg!(debug_assertions);
#[cfg(target_pointer_width = "32")]
fn width() -> u32 { 32 }
#[cfg(target_pointer_width = "64")]
fn width() -> u32 { 64 }
fn main() {
    let unixy = cfg!(any(unix, windows));
    println!("{} {} {}", unixy, cfg!(all(target_os = "linux", target_arch = "arm")), cfg!(not(target_endian = "big")));
    println!("{} {} {}", cfg!(feature = "nope"), cfg!(test), cfg!(target_pointer_width = "64"));
    if DBG { println!("debug"); }
    let n = if cfg!(target_family = "unix") { 1 } else { 2 };
    println!("{} {}", n, width());
    println!("{}", cfg!(debug_assertions) || !cfg!(debug_assertions));
    if cfg!(target_os = "linux") { println!("on linux"); }
}
