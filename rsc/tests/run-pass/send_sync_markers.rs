//@ milestone: M6
// G241: Send and Sync as markers: bounds, where clauses, supertraits,
// `dyn Tr + Send + Sync`, imports, and `unsafe impl Send/Sync` (a no-op)
use std::marker::{Send, Sync};
trait Job: Send + Sync { fn run(&self) -> i32; }
struct W<T>(T);
unsafe impl<T: Send> Send for W<T> {}
unsafe impl<T: core::marker::Sync> Sync for W<T> {}
impl Job for W<i32> { fn run(&self) -> i32 { self.0 } }
struct P(*mut u8);
unsafe impl Send for P {}
unsafe impl Sync for P {}
fn need<T: Send + Sync>(_: &T) -> &'static str { "need" }
fn go<J>(j: &J) -> i32 where J: Job + Send + Sync + ?Sized { j.run() }
fn boxed(b: Box<dyn Job + Send + Sync>) -> i32 { b.run() }
fn pass<T: Send + 'static>(t: T) -> T { t }
fn spawn<F: FnOnce() -> T + Send + 'static, T: Send + 'static>(f: F) -> T { f() }
fn main() {
    let w = W(5);
    println!("{} {} {}", go(&w), boxed(Box::new(W(6))), pass(w).0);
    let d: &(dyn Job + Sync) = &W(7);
    println!("{}", go(d));
    let p = P(core::ptr::null_mut());
    println!("{} {}", need(&p), p.0.is_null());
    let v = vec![1, 2, 3];
    println!("{}", spawn(move || v.len()));
}
