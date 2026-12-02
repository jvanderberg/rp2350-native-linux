//@ milestone: M6
// G100: `-> Option<Self::Item>` in an impl with `type Item = &'a T` has
// the impl's `'a`, not `&mut self`'s: the items outlive the next call.
struct It<'a> { v: &'a [i32], i: usize }
impl<'a> Iterator for It<'a> {
    type Item = &'a i32;
    fn next(&mut self) -> Option<Self::Item> { let r = self.v.get(self.i); self.i += 1; r }
}

struct Node { val: i32, next: Option<Box<Node>> }
struct List { head: Option<Box<Node>> }
struct Iter<'a> { cur: Option<&'a Node> }
impl<'a> Iterator for Iter<'a> {
    type Item = &'a i32;
    fn next(&mut self) -> Option<Self::Item> {
        self.cur.map(|n| {
            self.cur = n.next.as_ref().map(|b| &**b);
            &n.val
        })
    }
}
struct IterMut<'a> { cur: Option<&'a mut Node> }
impl<'a> Iterator for IterMut<'a> {
    type Item = &'a mut i32;
    fn next(&mut self) -> Option<Self::Item> {
        self.cur.take().map(|n| {
            self.cur = n.next.as_mut().map(|b| &mut **b);
            &mut n.val
        })
    }
}
impl List {
    fn push(&mut self, v: i32) { let old = self.head.take(); self.head = Some(Box::new(Node { val: v, next: old })); }
    fn iter(&self) -> Iter<'_> { Iter { cur: self.head.as_ref().map(|b| &**b) } }
    fn iter_mut(&mut self) -> IterMut<'_> { IterMut { cur: self.head.as_mut().map(|b| &mut **b) } }
}
fn main() {
    let v = vec![1, 2, 3];
    let mut it = It { v: &v, i: 0 };
    let a = it.next();
    let b = it.next();
    println!("{:?} {:?}", a, b);
    let mut keep = Vec::new();
    for x in (It { v: &v, i: 1 }) { keep.push(x); }
    println!("{:?}", keep);

    let mut l = List { head: None };
    for i in 1..=4 { l.push(i); }
    let mut li = l.iter();
    let (p, q) = (li.next(), li.next());
    println!("{:?} {:?}", p, q);
    let mut ms: Vec<&mut i32> = Vec::new();
    for m in l.iter_mut() { ms.push(m); }
    for m in ms.iter_mut() { **m *= 10; }
    let all: Vec<&i32> = l.iter().collect();
    println!("{:?}", all);
}
