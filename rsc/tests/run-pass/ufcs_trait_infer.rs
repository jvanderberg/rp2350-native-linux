//@ milestone: M5
// UFCS trait calls whose trait arguments are inferred from the impls that
// may apply (fuzz bug 11), and qualified paths `<T as Trait>::item`.
struct M(u32);
impl PartialEq<u32> for M { fn eq(&self, o: &u32) -> bool { self.0 == *o } }
trait Named { fn name() -> &'static str; }
impl Named for u8 { fn name() -> &'static str { "u8" } }
fn main() {
    let a: Option<u8> = Some(1);
    let r: Result<i64, u8> = Ok(2);
    println!("{} {}", PartialEq::eq(&a, &None), PartialEq::ne(&r, &Ok(2)));
    println!("{} {}", <Option<u8> as PartialEq>::eq(&a, &None), <Result<i64, u8> as PartialEq>::ne(&r, &Ok(2)));
    println!("{} {}", <M as PartialEq<u32>>::eq(&M(3), &3), <u8 as Named>::name());
    println!("{} {}", <u8>::name(), <u8 as Clone>::clone(&7));
}
