//@ milestone: M6
// G139: `self: Box<Self>` receivers (A's a02_trait_concrete)
//@ rank: 3
//@ item: trait method `self: Box<Self>`, called on Box<Concrete> (static dispatch)
trait Consume { fn consume(self: Box<Self>) -> String; }
struct A(String);
impl Consume for A { fn consume(self: Box<Self>) -> String { self.0 } }
fn main() {
    let b = Box::new(A("hi".to_string()));
    println!("{}", b.consume());
}
