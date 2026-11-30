//@ milestone: M6
// G139: `self: Box<Self>` receivers (A's a06_return_self)
//@ rank: 3
//@ item: `self: Box<Self>` that returns its box (a builder / linked list pop)
struct List { head: i32, tail: Option<Box<List>> }
impl List {
    fn pop(self: Box<Self>) -> (i32, Option<Box<List>>) { (self.head, self.tail) }
    fn push(self: Box<Self>, v: i32) -> Box<List> { Box::new(List { head: v, tail: Some(self) }) }
}
fn main() {
    let l = Box::new(List { head: 1, tail: None }).push(2).push(3);
    let (h, rest) = l.pop();
    let (h2, _) = rest.unwrap().pop();
    println!("{} {}", h, h2);
}
