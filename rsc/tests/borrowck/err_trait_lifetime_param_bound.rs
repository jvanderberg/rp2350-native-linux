//@ milestone: M6
//@ expect: reject
//@ known: borrowck: a bound's lifetime argument (`T: Get<'a>`) is erased, so the trait method's `'a` is fresh per call (G154)
// The `T: P<'static>` miss: a bound's lifetime never reaches borrowck. Here
// `t.get()` is `&'a str` with `'a` the caller's, not `'static`.
trait Get<'a> { fn get(&self) -> &'a str; }
fn f<'a, T: Get<'a>>(t: &T) -> &'static str { t.get() }
fn main() {}
