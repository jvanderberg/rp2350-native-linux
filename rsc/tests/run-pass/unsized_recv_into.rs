//@ milestone: M6
// G151: a by-value trait method on an unsized place (`str`, `[T]`, dyn)
// autorefs: `line[4..].into()` is `Into for &str`'s (rustc's implicit
// `Self: Sized` rules out the blanket `Into for T` at T = str).
trait Total { fn total(self) -> u32; }
impl<'a> Total for &'a [u8] {
    fn total(self) -> u32 { self.iter().map(|&b| b as u32).sum() }
}
trait Shape { fn area(&self) -> u32; }
struct Sq(u32);
impl Shape for Sq { fn area(&self) -> u32 { self.0 * self.0 } }
trait Twice { fn twice(self) -> u32; }
impl<'a> Twice for &'a dyn Shape { fn twice(self) -> u32 { 2 * self.area() } }
fn main() {
    let line = "key=value";
    let s: String = line[4..].into();
    let bytes = line.as_bytes();
    let t = bytes[..3].total();
    let b: Box<dyn Shape> = Box::new(Sq(3));
    let w = (*b).twice();
    let o: String = s[1..].to_string();
    println!("{} {} {} {}", s, t, w, o);
}
