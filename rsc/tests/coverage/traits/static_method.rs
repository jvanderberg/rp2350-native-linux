//@ rank: 2
//@ item: a trait fn without self, called as T::make()
//@ src: Book 10.2
trait Animal {
    fn new(name: &str) -> Self;
    fn name(&self) -> String;
    fn baby_name() -> String { String::from("baby") }
}
struct Dog(String);
impl Animal for Dog {
    fn new(name: &str) -> Self { Dog(name.to_string()) }
    fn name(&self) -> String { self.0.clone() }
}
fn make<T: Animal>(n: &str) -> T { T::new(n) }
fn main() {
    let d: Dog = make("rex");
    let e = Dog::new("fido");
    println!("{} {} {}", d.name(), e.name(), Dog::baby_name());
}
