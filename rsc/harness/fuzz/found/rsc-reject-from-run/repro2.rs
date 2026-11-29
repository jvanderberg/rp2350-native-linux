// rsc-reject (sema), from-run's second shape at 20f1deb (seed 8700064): a trait method with
// two impls for different Rhs (derived PartialOrd<S> and PartialOrd<u16>) called with an
// argument that calls Holder::run; rsc: error[E0308]: mismatched types: expected `&_`, found
// `&S` (line 18). The same with .eq(..); `==`, the argument bound to a local first, and an
// argument without the run call work.
struct Holder<F> {
    f: F,
}
impl<F> Holder<F> {
    fn run<A, R>(&self, a: A) -> R where F: Fn(A) -> R { (self.f)(a) }
}
#[derive(PartialEq, PartialOrd, Clone, Copy)]
struct S { f0: u16 }
impl PartialEq<u16> for S { fn eq(&self, o: &u16) -> bool { self.f0 == *o } }
impl PartialOrd<u16> for S { fn partial_cmp(&self, o: &u16) -> Option<std::cmp::Ordering> { self.f0.partial_cmp(o) } }
fn main() {
    let h = Holder { f: |c: u8| c as u16 }; let c = S { f0: 3 };
    println!("{:?}", c.partial_cmp(&S { f0: { let r: u16 = h.run(1u8); r } }));
}
