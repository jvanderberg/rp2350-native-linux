//@ milestone: M6
// G208: rustc's implicit `Sized` on an impl's bare-parameter self type:
// `impl<I: It> SpecOf for I` isn't for a dyn, beside `impl SpecOf for
// dyn It<Item = u32>` (concrete) or `impl<T> SpecOf for dyn It<Item = T>`
// (generic: a dyn's arguments substituted, unified and matched), directly
// and through `impl<I: SpecOf + ?Sized> It for &mut I` (P's sized-rule)
mod direct_concrete {
trait It {
    type Item;
    fn next(&mut self) -> Option<Self::Item>;
    fn spec() -> u8 where Self: Sized { 0 }
}
trait SpecOf: It { fn spec_of() -> u8; }
impl<I: It> SpecOf for I { fn spec_of() -> u8 { I::spec() } }
impl SpecOf for dyn It<Item = u32> { fn spec_of() -> u8 { 9 } }
struct C;
impl It for C { type Item = u32; fn next(&mut self) -> Option<u32> { None } fn spec() -> u8 { 7 } }
pub fn main() { println!("{} {}", <dyn It<Item = u32> as SpecOf>::spec_of(), <C as SpecOf>::spec_of()); }
}
mod direct_generic {
trait It {
    type Item;
    fn next(&mut self) -> Option<Self::Item>;
    fn spec() -> u8 where Self: Sized { 0 }
}
trait SpecOf: It { fn spec_of() -> u8; }
impl<I: It> SpecOf for I { fn spec_of() -> u8 { I::spec() } }
impl<T> SpecOf for dyn It<Item = T> { fn spec_of() -> u8 { 9 } }
struct C;
impl It for C { type Item = u32; fn next(&mut self) -> Option<u32> { None } fn spec() -> u8 { 7 } }
pub fn main() { println!("{} {}", <dyn It<Item = u32> as SpecOf>::spec_of(), <C as SpecOf>::spec_of()); }
}
mod via_mut_concrete {
trait It {
    type Item;
    fn next(&mut self) -> Option<Self::Item>;
    fn spec() -> u8 where Self: Sized { 0 }
}
trait SpecOf: It { fn spec_of() -> u8; }
impl<I: It> SpecOf for I { fn spec_of() -> u8 { I::spec() } }
impl SpecOf for dyn It<Item = u32> { fn spec_of() -> u8 { 9 } }
struct C;
impl It for C { type Item = u32; fn next(&mut self) -> Option<u32> { None } fn spec() -> u8 { 7 } }
impl<I: SpecOf + ?Sized> It for &mut I { type Item = I::Item; fn next(&mut self) -> Option<I::Item> { (**self).next() } fn spec() -> u8 { I::spec_of() } }
fn sp<I: It>(_: &I) -> u8 { I::spec() }
pub fn main() { let mut c = C; let mut b: Box<dyn It<Item = u32>> = Box::new(C); let r: &mut dyn It<Item = u32> = &mut *b; let rc = &mut c; println!("{} {}", sp(&r), sp(&rc)); }
}
mod via_mut_generic {
trait It {
    type Item;
    fn next(&mut self) -> Option<Self::Item>;
    fn spec() -> u8 where Self: Sized { 0 }
}
trait SpecOf: It { fn spec_of() -> u8; }
impl<I: It> SpecOf for I { fn spec_of() -> u8 { I::spec() } }
impl<T> SpecOf for dyn It<Item = T> { fn spec_of() -> u8 { 9 } }
struct C;
impl It for C { type Item = u32; fn next(&mut self) -> Option<u32> { None } fn spec() -> u8 { 7 } }
impl<I: SpecOf + ?Sized> It for &mut I { type Item = I::Item; fn next(&mut self) -> Option<I::Item> { (**self).next() } fn spec() -> u8 { I::spec_of() } }
fn sp<I: It>(_: &I) -> u8 { I::spec() }
pub fn main() { let mut c = C; let mut b: Box<dyn It<Item = u32>> = Box::new(C); let r: &mut dyn It<Item = u32> = &mut *b; let rc = &mut c; println!("{} {}", sp(&r), sp(&rc)); }
}
fn main() {
    direct_concrete::main();
    direct_generic::main();
    via_mut_concrete::main();
    via_mut_generic::main();
}
