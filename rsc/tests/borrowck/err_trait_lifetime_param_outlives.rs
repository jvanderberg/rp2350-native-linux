//@ milestone: M6
//@ expect: E0597
// G154: a word from a trait method with the trait's lifetime outlives the string it borrows
trait Parse<'a> { fn word(&mut self) -> Option<&'a str>; }
struct P<'a> { s: &'a str }
impl<'a> Parse<'a> for P<'a> { fn word(&mut self) -> Option<&'a str> { Some(self.s) } }
fn main() {
    let w;
    {
        let src = String::from("ab");
        let mut p = P { s: &src };
        w = p.word();
    }
    println!("{:?}", w);
}
