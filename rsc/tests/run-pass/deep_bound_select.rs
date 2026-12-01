//@ milestone: M6
// G181: a bound selected 40 levels deep (`impl<T: Tr> Tr for Option<T>`):
// select_depth's limit was 32, a silent E0277; it's 64 now, then E0275.
trait Tr { fn d(&self) -> u32; }
impl Tr for u8 { fn d(&self) -> u32 { 0 } }
impl<T: Tr> Tr for Option<T> { fn d(&self) -> u32 { match self { Some(x) => 1 + x.d(), None => 0 } } }
fn need<T: Tr>(t: T) -> u32 { t.d() }
fn main() { let x: Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<u8>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>>> = Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(Some(1u8)))))))))))))))))))))))))))))))))))))))); println!("{}", need(x)); }
