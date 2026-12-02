//@ rank: 2
//@ item: a trait with an associated type
//@ src: Book 19.2
trait Container {
    type Item;
    fn get(&self, i: usize) -> Option<&Self::Item>;
    fn first(&self) -> Option<&Self::Item> { self.get(0) }
}
struct Stack { items: Vec<String> }
impl Container for Stack {
    type Item = String;
    fn get(&self, i: usize) -> Option<&String> { self.items.get(i) }
}
fn show<C: Container>(c: &C) -> usize where C::Item: std::fmt::Debug {
    println!("{:?}", c.first());
    0
}
fn main() {
    let s = Stack { items: vec!["a".into()] };
    show(&s);
    println!("{:?}", s.get(3));
}
