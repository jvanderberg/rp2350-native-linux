//@ milestone: M6
//@ expect: E0515
// the impl method's return isn't the trait's lifetime
trait Get<'a> { fn get(&self) -> &'a str; }
struct S<'a>(&'a str);
impl<'a> Get<'a> for S<'a> { fn get(&self) -> &'a str { let t = String::new(); &t } }
fn main() {}
