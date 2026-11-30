//@ milestone: M6
//@ expect: accept
//@ known: S: G100 (`fn next(&mut self) -> Option<Self::Item>` with `Item = &'a T`: the result's slot takes `&mut self`'s lifetime, so kept items are E0499)
// The borrow-heavy core of P's linked_list port (rsc6/ports
// tests/ports/linked_list.rs): pop through `take().map` with a closure
// writing `self.head`, peek/peek_mut, reverse, Iter and IterMut over
// `Option<&'a (mut) Node>` with `take()`, a sorted-insert `&mut` cursor,
// IntoIter, and a non-recursive Drop. (`as_deref`/`as_deref_mut` and
// `map_or` spelled out.)

struct Node<T> {
    elem: T,
    next: Link<T>,
}

type Link<T> = Option<Box<Node<T>>>;

pub struct List<T> {
    head: Link<T>,
    len: usize,
}

impl<T> List<T> {
    pub fn new() -> Self {
        List { head: None, len: 0 }
    }

    pub fn push(&mut self, elem: T) {
        let node = Box::new(Node { elem, next: self.head.take() });
        self.head = Some(node);
        self.len += 1;
    }

    pub fn pop(&mut self) -> Option<T> {
        self.head.take().map(|node| {
            self.head = node.next;
            self.len -= 1;
            node.elem
        })
    }

    pub fn peek(&self) -> Option<&T> {
        self.head.as_ref().map(|node| &node.elem)
    }

    pub fn peek_mut(&mut self) -> Option<&mut T> {
        self.head.as_mut().map(|node| &mut node.elem)
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.head.is_none()
    }

    pub fn reverse(&mut self) {
        let mut prev: Link<T> = None;
        let mut cur = self.head.take();
        while let Some(mut node) = cur {
            cur = node.next.take();
            node.next = prev;
            prev = Some(node);
        }
        self.head = prev;
    }

    pub fn iter(&self) -> Iter<'_, T> {
        Iter { next: self.head.as_ref().map(|b| &**b) }
    }

    pub fn iter_mut(&mut self) -> IterMut<'_, T> {
        IterMut { next: self.head.as_mut().map(|b| &mut **b) }
    }
}

impl<T: PartialOrd> List<T> {
    /// Insert keeping the list sorted ascending.
    pub fn insert_sorted(&mut self, elem: T) {
        let mut cursor = &mut self.head;
        while cursor.as_ref().map(|n| n.elem < elem).unwrap_or(false) {
            cursor = &mut cursor.as_mut().unwrap().next;
        }
        let next = cursor.take();
        *cursor = Some(Box::new(Node { elem, next }));
        self.len += 1;
    }
}

impl<T> Drop for List<T> {
    fn drop(&mut self) {
        let mut cur = self.head.take();
        while let Some(mut node) = cur {
            cur = node.next.take();
        }
    }
}

pub struct Iter<'a, T> {
    next: Option<&'a Node<T>>,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<Self::Item> {
        self.next.map(|node| {
            self.next = node.next.as_ref().map(|b| &**b);
            &node.elem
        })
    }
}

pub struct IterMut<'a, T> {
    next: Option<&'a mut Node<T>>,
}

impl<'a, T> Iterator for IterMut<'a, T> {
    type Item = &'a mut T;
    fn next(&mut self) -> Option<Self::Item> {
        self.next.take().map(|node| {
            self.next = node.next.as_mut().map(|b| &mut **b);
            &mut node.elem
        })
    }
}

pub struct IntoIter<T>(List<T>);

impl<T> Iterator for IntoIter<T> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        self.0.pop()
    }
}

impl<T> IntoIterator for List<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;
    fn into_iter(self) -> IntoIter<T> {
        IntoIter(self)
    }
}


struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn main() {
    let mut l: List<i32> = List::new();
    for x in [3, 1, 2] {
        l.push(x);
    }
    if let Some(top) = l.peek_mut() {
        *top *= 10;
    }
    for x in l.iter_mut() {
        *x += 1;
    }
    let mut keep: Vec<&i32> = Vec::new();
    for x in l.iter() {
        keep.push(x);
    }
    println!("{:?} {:?} {}", keep, l.peek(), l.len());
    l.reverse();
    l.insert_sorted(0);
    l.insert_sorted(5);
    println!("{:?} {}", l.pop(), l.is_empty());
    let mut sum = 0;
    for x in l {
        sum += x;
    }
    let mut n: List<Noisy> = List::new();
    n.push(Noisy("a"));
    n.push(Noisy("b"));
    println!("{}", sum);
}
