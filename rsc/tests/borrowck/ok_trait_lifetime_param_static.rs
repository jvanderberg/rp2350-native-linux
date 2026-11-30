//@ milestone: M6
//@ expect: accept
// G154: a trait lifetime param bound at 'static and at a borrow
trait Get<'a> { fn val(&self) -> &'a str; }
struct S;
impl Get<'static> for S { fn val(&self) -> &'static str { "s" } }
fn f<T: Get<'static>>(t: &T) -> &'static str { t.val() }
impl<'a> Get<'a> for &'a str { fn val(&self) -> &'a str { *self } }
fn main() { let x = String::from("k"); let r: &str = (&x[..]).val(); println!("{} {}", f(&S), r); }
