//@ milestone: M6
// G39: Option::as_deref / as_deref_mut, as a Box linked list's iter and
// peek_mut use them, and Option<String> as Option<&str>.
struct Node {
    val: i32,
    next: Option<Box<Node>>,
}
struct List {
    head: Option<Box<Node>>,
}
struct Iter<'a> {
    next: Option<&'a Node>,
}
impl<'a> Iterator for Iter<'a> {
    type Item = &'a i32;
    fn next(&mut self) -> Option<&'a i32> {
        match self.next {
            Some(node) => {
                self.next = node.next.as_deref();
                Some(&node.val)
            }
            None => None,
        }
    }
}
impl List {
    fn push(&mut self, val: i32) {
        let old = self.head.take();
        self.head = Some(Box::new(Node { val, next: old }));
    }
    fn iter(&self) -> Iter<'_> {
        Iter { next: self.head.as_deref() }
    }
    fn peek_mut(&mut self) -> Option<&mut i32> {
        match self.head.as_deref_mut() {
            Some(n) => Some(&mut n.val),
            None => None,
        }
    }
}
fn main() {
    let mut l = List { head: None };
    for i in 1..5 {
        l.push(i * 10);
    }
    if let Some(v) = l.peek_mut() {
        *v += 1;
    }
    let v: Vec<&i32> = l.iter().collect();
    println!("{:?}", v);
    let name: Option<String> = Some(String::from("ferris"));
    let none: Option<String> = None;
    println!("{:?} {:?} {}", name.as_deref(), none.as_deref(), name.as_deref().map_or(0, |s| s.len()));
    let mut b: Option<Box<[u8; 2]>> = Some(Box::new([1, 2]));
    if let Some(a) = b.as_deref_mut() {
        a[1] = 9;
    }
    println!("{:?}", b.as_deref());
}
