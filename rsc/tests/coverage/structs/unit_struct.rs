//@ rank: 3
//@ item: unit-like struct with a trait impl
//@ src: Book 5.1
#[derive(Debug, PartialEq)]
struct AlwaysEqual;
trait Speak {
    fn speak(&self) -> String;
}
impl Speak for AlwaysEqual {
    fn speak(&self) -> String {
        "equal".to_string()
    }
}
fn main() {
    let a = AlwaysEqual;
    println!("{:?} {} {}", a, a.speak(), a == AlwaysEqual);
}
