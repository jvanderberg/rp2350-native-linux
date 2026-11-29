//@ milestone: M5
// A binary search tree of Option<Box<Tree>>: insert, contains, height,
// in-order walk into a Vec, min and max.

struct Tree {
    key: i32,
    left: Option<Box<Tree>>,
    right: Option<Box<Tree>>,
}

fn insert(t: &mut Option<Box<Tree>>, key: i32) -> bool {
    match t {
        None => {
            *t = Some(Box::new(Tree { key, left: None, right: None }));
            true
        }
        Some(n) => {
            if key < n.key {
                insert(&mut n.left, key)
            } else if key > n.key {
                insert(&mut n.right, key)
            } else {
                false
            }
        }
    }
}

fn contains(t: &Option<Box<Tree>>, key: i32) -> bool {
    match t {
        None => false,
        Some(n) => {
            if key == n.key {
                true
            } else if key < n.key {
                contains(&n.left, key)
            } else {
                contains(&n.right, key)
            }
        }
    }
}

fn height(t: &Option<Box<Tree>>) -> u32 {
    match t {
        None => 0,
        Some(n) => {
            let l = height(&n.left);
            let r = height(&n.right);
            1 + if l > r { l } else { r }
        }
    }
}

fn walk(t: &Option<Box<Tree>>, out: &mut Vec<i32>) {
    if let Some(n) = t {
        walk(&n.left, out);
        out.push(n.key);
        walk(&n.right, out);
    }
}

fn min(t: &Option<Box<Tree>>) -> Option<i32> {
    let mut cur = t;
    let mut best: Option<i32> = None;
    while let Some(n) = cur {
        best = Some(n.key);
        cur = &n.left;
    }
    best
}

fn max(t: &Option<Box<Tree>>) -> Option<i32> {
    match t {
        None => None,
        Some(n) => match max(&n.right) {
            Some(k) => Some(k),
            None => Some(n.key),
        },
    }
}

fn main() {
    let mut t: Option<Box<Tree>> = None;
    let keys = [50, 30, 70, 20, 40, 60, 80, 30, 65, 10];
    for i in 0..keys.len() {
        let added = insert(&mut t, keys[i]);
        print!("{}{} ", keys[i], if added { "+" } else { "=" });
    }
    println!();
    let mut v: Vec<i32> = Vec::new();
    walk(&t, &mut v);
    for i in 0..v.len() {
        print!("{} ", v[i]);
    }
    println!("({} keys)", v.len());
    println!("height {} min {:?} max {:?}", height(&t), min(&t), max(&t));
    println!("{} {} {}", contains(&t, 65), contains(&t, 66), contains(&t, 10));
    let e: Option<Box<Tree>> = None;
    println!("{} {:?} {:?}", height(&e), min(&e), max(&e));
}
