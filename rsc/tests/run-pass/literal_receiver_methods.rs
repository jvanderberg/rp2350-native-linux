//@ milestone: M5
// A method of a blanket impl on an integer or float literal's type
// (`5.to_string()`'s shape, docs/rsc-m5-format.md gap C): found through the
// impl that applies to any T, the literal then defaulting to i32 (f64);
// and with a trait's one impl for an integer type, the literal becomes
// that type (as rustc's inference).
use std::fmt::Display;
trait Show { fn show(&self) -> String; }
impl<T: Display + ?Sized> Show for T { fn show(&self) -> String { format!("<{}>", self) } }
trait Twice { fn twice(&self) -> Self; }
impl Twice for i64 { fn twice(&self) -> i64 { *self * 2 } }
trait Half { fn half(self) -> Self; }
impl Half for f32 { fn half(self) -> f32 { self / 2.0 } }
trait Bits { fn bits(&self) -> u32; }
impl Bits for u8 { fn bits(&self) -> u32 { 8 } }
impl Bits for u16 { fn bits(&self) -> u32 { 16 } }
fn main() {
    let x = 5;
    println!("{} {} {} {}", 5.show(), x.show(), 2.5.show(), (-3).show());
    let y = 3_000_000_000;
    println!("{} {}", y.twice(), 1.5.half());
    let b = 7u16;
    println!("{} {}", b.bits(), 255u8.bits());
}
