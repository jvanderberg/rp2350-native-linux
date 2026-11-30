//@ milestone: M6
// G139: `self: Box<Self>` receivers (A's a01_inherent)
//@ rank: 3
//@ item: inherent `self: Box<Self>` on a concrete type
struct Node { v: i32, next: Option<Box<Node>> }
impl Node {
    fn into_value(self: Box<Self>) -> i32 { self.v }
    fn len(self: Box<Self>) -> usize { match self.next { Some(n) => 1 + n.len(), None => 1 } }
}
fn main() {
    let n = Box::new(Node { v: 7, next: Some(Box::new(Node { v: 8, next: None })) });
    println!("{}", n.len());
    println!("{}", Box::new(Node { v: 3, next: None }).into_value());
}
