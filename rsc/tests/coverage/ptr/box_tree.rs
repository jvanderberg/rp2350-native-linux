//@ rank: 3
//@ item: a binary tree Option<Box<Node>> insert and in-order walk
//@ src: std
#[derive(Debug)]
struct Node { v: i32, left: Option<Box<Node>>, right: Option<Box<Node>> }
impl Node {
    fn new(v: i32) -> Self { Node { v, left: None, right: None } }
    fn insert(&mut self, v: i32) {
        let slot = if v < self.v { &mut self.left } else { &mut self.right };
        match slot {
            Some(n) => n.insert(v),
            None => *slot = Some(Box::new(Node::new(v))),
        }
    }
    fn walk(&self, out: &mut Vec<i32>) {
        if let Some(l) = &self.left { l.walk(out); }
        out.push(self.v);
        if let Some(r) = &self.right { r.walk(out); }
    }
    fn depth(&self) -> usize {
        1 + self.left.as_ref().map_or(0, |n| n.depth()).max(self.right.as_ref().map_or(0, |n| n.depth()))
    }
}
fn main() {
    let mut root = Node::new(5);
    for v in [3, 8, 1, 4, 9, 7] { root.insert(v); }
    let mut out = Vec::new();
    root.walk(&mut out);
    println!("{:?} {}", out, root.depth());
}
