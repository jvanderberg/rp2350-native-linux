//@ rank: 2
//@ item: a manual impl PartialEq
//@ src: std
struct Book { isbn: u32, title: String }
impl PartialEq for Book {
    fn eq(&self, other: &Self) -> bool { self.isbn == other.isbn }
}
#[derive(Debug)]
struct Celsius(f64);
#[derive(Debug)]
struct Fahrenheit(f64);
impl PartialEq<Fahrenheit> for Celsius {
    fn eq(&self, other: &Fahrenheit) -> bool { self.0 * 9.0 / 5.0 + 32.0 == other.0 }
}
fn main() {
    let a = Book { isbn: 1, title: "x".into() };
    let b = Book { isbn: 1, title: "y".into() };
    println!("{} {} {}", a == b, a.title != b.title, Celsius(100.0) == Fahrenheit(212.0));
}
