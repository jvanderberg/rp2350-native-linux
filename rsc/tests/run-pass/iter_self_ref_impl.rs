//@ milestone: M6
// G44: `-> Self` in an impl for a reference type (or a tuple holding one) carries
// the impl's lifetimes, not a fresh elided one (E0106 before).
trait D { fn d() -> Self; fn me(&self) -> Self; }
impl<'a> D for &'a str { fn d() -> Self { "x" } fn me(&self) -> Self { *self } }
struct P<'a>(&'a u8);
impl<'a> P<'a> { fn get(&self) -> Self { P(self.0) } }
impl<'a> D for (&'a u8, u8) { fn d() -> Self { (&3, 1) } fn me(&self) -> Self { *self } }
fn main() { let s: &str = D::d(); println!("{} {}", s, s.me()); let b = 5u8; println!("{}", P(&b).get().0); }
