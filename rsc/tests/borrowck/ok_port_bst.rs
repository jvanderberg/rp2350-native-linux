//@ milestone: M6
//@ expect: accept
// The borrow-heavy core of P's bst port (rsc6/ports tests/ports/bst.rs):
// a `&mut` slot cursor in insert, `Option<&mut>` reassigned in get_mut,
// remove by in-order successor with take/replace, and an explicit-stack
// `Iter<'a>`. (`as_deref` spelled `.as_ref().map(|b| &**b)`.)

use std::cmp::Ordering;


type Tree<K, V> = Option<Box<Node<K, V>>>;


struct Node<K, V> {
    key: K,
    val: V,
    left: Tree<K, V>,
    right: Tree<K, V>,
}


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

fn main() {
    let mut t: TreeMap<i32, String> = TreeMap::new();
    for k in [5, 3, 8, 1, 4, 7, 9, 6] {
        t.insert(k, k.to_string());
    }
    t.insert(4, String::from("four"));
    if let Some(v) = t.get_mut(&7) {
        v.push('!');
    }
    let seen: Vec<i32> = Vec::new();
    let mut keys = seen;
    for (k, v) in t.iter() {
        keys.push(*k);
        print!("{}={} ", k, v);
    }
    println!();
    println!("{:?} {:?}", t.remove(&5), t.remove(&42));
    println!("{} {} {:?} {:?}", t.len(), t.height(), t.min(), t.get(&4));
    let mut n = 0;
    for (k, _) in t.iter() {
        n += *k;
    }
    println!("{} {:?}", n, keys);
}
