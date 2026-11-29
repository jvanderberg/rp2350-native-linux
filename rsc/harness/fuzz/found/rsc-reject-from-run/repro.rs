// rsc-reject (sema), a regression at 20f1deb (from 83d4142, S's G22-G27 merge; 67b541f is
// fine): T::from(x) whose argument calls a method with a `where F: Fn(A) -> R` clause takes
// the argument as T, as if the reflexive From<T> for T were chosen; rsc: error[E0308]:
// mismatched types: expected `i32`, found `u16` (line 15). The same with `as u16` on the
// block, and with u32::from. <i32 as From<u16>>::from(..), a free generic fn (call1)
// in place of run, and the result bound first (let r: u16 = h.run(1); i32::from(r)) work.
struct Holder<F> {
    f: F,
}
impl<F> Holder<F> {
    fn run<A, R>(&self, a: A) -> R where F: Fn(A) -> R { (self.f)(a) }
}
fn main() {
    let h = Holder { f: |c: u8| c as u16 };
    let v: i32 = i32::from({ let r: u16 = h.run(1u8); r });
    println!("{}", v);
}
