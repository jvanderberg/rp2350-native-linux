//@ rank: 4
//@ item: PhantomData marker types
//@ src: RBE 16.8
use std::marker::PhantomData;
#[derive(Debug, Clone, Copy)]
struct Meters;
#[derive(Debug, Clone, Copy)]
struct Feet;
#[derive(Debug, Clone, Copy)]
struct Length<U> { v: f64, unit: PhantomData<U> }
impl<U> Length<U> {
    fn new(v: f64) -> Self { Length { v, unit: PhantomData } }
    fn add(self, o: Length<U>) -> Length<U> { Length::new(self.v + o.v) }
}
fn main() {
    let a: Length<Meters> = Length::new(1.5);
    let b = a.add(Length::new(2.0));
    let f: Length<Feet> = Length::new(3.0);
    println!("{} {}", b.v, f.v);
}
