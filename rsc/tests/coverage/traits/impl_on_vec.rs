//@ rank: 2
//@ item: a user trait implemented for Vec<T>, i32, str
//@ src: Book 10.2
trait Stats { fn mean(&self) -> f64; }
impl Stats for Vec<f64> {
    fn mean(&self) -> f64 { self.iter().sum::<f64>() / self.len() as f64 }
}
trait Double { fn double(&self) -> Self; }
impl Double for i32 { fn double(&self) -> i32 { self * 2 } }
trait Shout { fn shout(&self) -> String; }
impl Shout for str { fn shout(&self) -> String { self.to_uppercase() + "!" } }
fn main() {
    println!("{} {} {}", vec![1.0, 2.0, 4.5].mean(), 21.double(), "hey".shout());
}
