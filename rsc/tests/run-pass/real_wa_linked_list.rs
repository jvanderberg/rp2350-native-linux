//@ milestone: M6
// WORKAROUND COPY of tests/ports/linked_list.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P3 = G39, R1 = 3.7.4.
// Remove it when tests/ports/linked_list.rs passes as written.
// linked_list: a singly linked stack with Box, the classic "too many
// lists" shape: push/pop/peek, iter/iter_mut/into_iter, reverse in place,
// Display, Drop without recursion, and a generic sorted insert.
use std::fmt;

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
        while cursor.as_ref().map_or(false, |n| n.elem < elem) {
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

impl<T: fmt::Display> fmt::Display for List<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[")?;
        for (i, x) in self.iter().enumerate() {
            if i > 0 {
                write!(f, " -> ")?;
            }
            write!(f, "{}", x)?;
        }
        write!(f, "]")
    }
}

impl<T> FromIterator<T> for List<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut list = List::new();
        for x in iter {
            list.push(x);
        }
        list.reverse();
        list
    }
}

struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn main() {
    let mut list = List::new();
    assert!(list.is_empty());
    for i in 1..=5 {
        list.push(i * 10);
    }
    println!("{} (len {})", list, list.len());
    println!("peek {:?}", list.peek());
    if let Some(top) = list.peek_mut() {
        *top += 1;
    }
    println!("pop {:?}, pop {:?}", list.pop(), list.pop());
    list.reverse();
    println!("reversed {}", list);
    for x in list.iter_mut() {
        *x *= 2;
    }
    let sum: i32 = list.iter().sum();
    println!("doubled {} sum {}", list, sum);

    let mut sorted = List::new();
    for w in "pear apple fig banana cherry apple".split(' ') {
        sorted.insert_sorted(w.to_string());
    }
    println!("sorted {}", sorted);
    let lens: Vec<usize> = sorted.iter().map(|s| s.len()).collect();
    println!("lens {:?}", lens);

    let squares: List<u64> = (1..7u64).map(|x| x * x).collect();
    println!("squares {}", squares);
    let evens: Vec<u64> = squares.into_iter().filter(|x| x % 2 == 0).collect();
    println!("even squares {:?}", evens);

    let mut big = List::new();
    for i in 0..100_000 {
        big.push(i);
    }
    println!("big len {}, top {:?}", big.len(), big.peek());
    drop(big);

    let mut noisy = List::new();
    noisy.push(Noisy("a"));
    noisy.push(Noisy("b"));
    noisy.push(Noisy("c"));
    let b = noisy.pop();
    println!("popped one");
    drop(b);
    println!("end of main");
}
