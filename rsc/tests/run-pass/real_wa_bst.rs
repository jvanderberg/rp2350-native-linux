//@ milestone: M6
// WORKAROUND COPY of tests/ports/bst.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P1 = G35, P3 = G39, P26 = G59.
// Remove it when tests/ports/bst.rs passes as written.
// bst: a binary search tree map with Option<Box<Node>>, generic over
// K: Ord and V: insert/get/remove (with the in-order successor), height,
// an in-order iterator with an explicit stack, range queries, map-style
// entry counting, and a pretty printer.
use std::cmp::Ordering;
use std::fmt::{self, Debug, Display};

type Tree<K, V> = Option<Box<Node<K, V>>>;

#[derive(Debug, Clone)]
struct Node<K, V> {
    key: K,
    val: V,
    left: Tree<K, V>,
    right: Tree<K, V>,
}

#[derive(Debug, Clone, Default)]
pub struct TreeMap<K, V> {
    root: Tree<K, V>,
    len: usize,
}

impl<K: Ord, V> TreeMap<K, V> {
    pub fn new() -> Self {
        TreeMap { root: None, len: 0 }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    /// Insert, returning the old value if the key was present.
    pub fn insert(&mut self, key: K, val: V) -> Option<V> {
        let mut slot = &mut self.root;
        while let Some(node) = slot {
            match key.cmp(&node.key) {
                Ordering::Less => slot = &mut node.left,
                Ordering::Greater => slot = &mut node.right,
                Ordering::Equal => return Some(std::mem::replace(&mut node.val, val)),
            }
        }
        *slot = Some(Box::new(Node { key, val, left: None, right: None }));
        self.len += 1;
        None
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        let mut cur = self.root.as_ref();
        while let Some(node) = cur {
            cur = match key.cmp(&node.key) {
                Ordering::Less => node.left.as_ref(),
                Ordering::Greater => node.right.as_ref(),
                Ordering::Equal => return Some(&node.val),
            };
        }
        None
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        let mut cur = self.root.as_mut();
        while let Some(node) = cur {
            cur = match key.cmp(&node.key) {
                Ordering::Less => node.left.as_mut(),
                Ordering::Greater => node.right.as_mut(),
                Ordering::Equal => return Some(&mut node.val),
            };
        }
        None
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let v = Self::remove_from(&mut self.root, key);
        if v.is_some() {
            self.len -= 1;
        }
        v
    }

    fn remove_from(tree: &mut Tree<K, V>, key: &K) -> Option<V> {
        let node = tree.as_mut()?;
        match key.cmp(&node.key) {
            Ordering::Less => Self::remove_from(&mut node.left, key),
            Ordering::Greater => Self::remove_from(&mut node.right, key),
            Ordering::Equal => {
                let mut boxed = tree.take().unwrap();
                *tree = match (boxed.left.take(), boxed.right.take()) {
                    (None, None) => None,
                    (Some(l), None) => Some(l),
                    (None, Some(r)) => Some(r),
                    (Some(l), Some(r)) => {
                        // Replace with the smallest node of the right subtree.
                        let mut right = Some(r);
                        let mut min = Self::take_min(&mut right);
                        min.left = Some(l);
                        min.right = right;
                        Some(min)
                    }
                };
                Some(boxed.val)
            }
        }
    }

    fn take_min(tree: &mut Tree<K, V>) -> Box<Node<K, V>> {
        if tree.as_ref().unwrap().left.is_some() {
            Self::take_min(&mut tree.as_mut().unwrap().left)
        } else {
            let mut node = tree.take().unwrap();
            *tree = node.right.take();
            node
        }
    }

    pub fn height(&self) -> usize {
        fn h<K, V>(t: &Tree<K, V>) -> usize {
            match t {
                None => 0,
                Some(n) => 1 + h(&n.left).max(h(&n.right)),
            }
        }
        h(&self.root)
    }

    pub fn iter(&self) -> Iter<'_, K, V> {
        let mut it = Iter { stack: Vec::new() };
        it.push_left(self.root.as_ref().map(|b| &**b));
        it
    }

    pub fn range<'a>(&'a self, lo: &'a K, hi: &'a K) -> Vec<(&'a K, &'a V)> {
        self.iter().skip_while(move |(k, _)| *k < lo).take_while(move |(k, _)| *k < hi).collect()
    }

    pub fn min(&self) -> Option<&K> {
        self.iter().next().map(|(k, _)| k)
    }
}

pub struct Iter<'a, K, V> {
    stack: Vec<&'a Node<K, V>>,
}

impl<'a, K, V> Iter<'a, K, V> {
    fn push_left(&mut self, mut node: Option<&'a Node<K, V>>) {
        while let Some(n) = node {
            self.stack.push(n);
            node = n.left.as_ref().map(|b| &**b);
        }
    }
}

impl<'a, K, V> Iterator for Iter<'a, K, V> {
    type Item = (&'a K, &'a V);
    fn next(&mut self) -> Option<Self::Item> {
        let n = self.stack.pop()?;
        self.push_left(n.right.as_ref().map(|b| &**b));
        Some((&n.key, &n.val))
    }
}

impl<K: Display, V: Debug> TreeMap<K, V> {
    fn pretty(&self) -> String {
        fn walk<K: Display, V: Debug>(t: &Tree<K, V>, prefix: &str, out: &mut String) {
            if let Some(n) = t {
                walk(&n.right, &format!("{}    ", prefix), out);
                out.push_str(&format!("{}{}={:?}\n", prefix, n.key, n.val));
                walk(&n.left, &format!("{}    ", prefix), out);
            }
        }
        let mut out = String::new();
        walk(&self.root, "", &mut out);
        out
    }
}

impl<K: Display + Ord, V: Display> Display for TreeMap<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("{")?;
        let mut first = true;
        for (k, v) in self.iter() {
            if !first {
                f.write_str(", ")?;
            }
            first = false;
            write!(f, "{}: {}", k, v)?;
        }
        f.write_str("}")
    }
}

fn main() {
    let mut t = TreeMap::new();
    for k in [50, 30, 70, 20, 40, 60, 80, 35, 45, 65] {
        assert!(t.insert(k, k * 10).is_none());
    }
    println!("len {} height {}", t.len(), t.height());
    println!("{}", t);
    print!("{}", t.pretty());
    println!("old value {:?}", t.insert(40, 4000));
    println!("get 45 {:?}, get 99 {:?}", t.get(&45), t.get(&99));
    if let Some(v) = t.get_mut(&20) {
        *v += 1;
    }
    let r: Vec<_> = t.range(&33, &66).into_iter().map(|(k, v)| format!("{}:{}", k, v)).collect();
    println!("range [33, 66): {:?}", r);
    for k in [30, 50, 20, 99, 70] {
        println!("remove {} -> {:?}, now {} (len {}, height {})", k, t.remove(&k), t, t.len(), t.height());
    }
    println!("min {:?}", t.min());

    // A word-count map with String keys.
    let text = "the cat sat on the mat the end";
    let mut counts: TreeMap<String, u32> = TreeMap::new();
    for w in text.split(' ') {
        match counts.get_mut(&w.to_string()) {
            Some(c) => *c += 1,
            None => {
                counts.insert(w.to_string(), 1);
            }
        }
    }
    println!("{}", counts);
    let copy = counts.clone();
    counts.remove(&"the".to_string());
    println!("after remove: {} / clone kept {}", counts.len(), copy.len());

    // A degenerate (sorted-insert) tree, and draining it.
    let mut chain: TreeMap<u32, ()> = TreeMap::new();
    for i in 0..200 {
        chain.insert(i, ());
    }
    println!("chain height {}", chain.height());
    let mut removed = 0;
    for i in (0..200).rev().step_by(3) {
        removed += chain.remove(&i).is_some() as u32;
    }
    let sum: u32 = chain.iter().map(|(k, _)| *k).sum();
    println!("removed {}, left {}, sum {}, height {}", removed, chain.len(), sum, chain.height());
}
