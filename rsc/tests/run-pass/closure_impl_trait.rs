//@ milestone: M6
// Argument-position `impl Trait`: plain bounds, Fn-trait bounds with closures,
// behind a reference, and mixed with written type parameters.
trait Sh { fn sh(&self) -> i32; }
impl Sh for i32 { fn sh(&self) -> i32 { *self * 2 } }
fn twice(x: impl Sh, y: &impl Sh) -> i32 { x.sh() + y.sh() }
fn apply(f: impl Fn(i32) -> i32, v: i32) -> i32 { f(v) }
fn appm(mut f: impl FnMut(i32), n: i32) { let mut i = 0; while i < n { f(i); i += 1; } }
fn gen<T: Copy>(t: T, f: impl FnOnce(T) -> T) -> T { f(t) }
fn main() {
    let k = 3;
    println!("{}", twice(4, &5));
    println!("{}", apply(|x| x + k, 10));
    let mut s = 0;
    appm(|i| s += i, 5);
    println!("{}", s);
    println!("{}", gen(7u8, |x| x + 1));
}
