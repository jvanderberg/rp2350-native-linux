//@ milestone: M6
//@ expect: accept
// NLL shapes in loops that rustc accepts: a `&mut` cursor walking a
// linked list, `Option<&mut T>` reborrowed per iteration, `as_mut`/`take`
// in loops, a borrow ended by a conditional `continue`, and a get-then-
// insert with the lookup's borrow ended before the insert.

use std::collections::HashMap;

struct Node { val: i32, next: Option<Box<Node>> }

fn push_back(head: &mut Option<Box<Node>>, val: i32) {
    let mut cur = head;
    while let Some(n) = cur {
        cur = &mut n.next;
    }
    *cur = Some(Box::new(Node { val, next: None }));
}

fn bump_all(head: &mut Option<Box<Node>>) -> i32 {
    let mut t = 0;
    let mut cur = head.as_mut();
    while let Some(n) = cur {
        n.val += 1;
        t += n.val;
        cur = n.next.as_mut();
    }
    t
}

fn sum(head: &Option<Box<Node>>) -> i32 {
    let mut t = 0;
    let mut cur = head.as_ref();
    while let Some(n) = cur {
        t += n.val;
        cur = n.next.as_ref();
    }
    t
}

fn pop_all(head: &mut Option<Box<Node>>) -> i32 {
    let mut t = 0;
    while let Some(mut n) = head.take() {
        t += n.val;
        *head = n.next.take();
    }
    t
}

fn last_mut(v: &mut Vec<i32>) -> &mut i32 {
    if v.is_empty() {
        v.push(0);
    }
    let n = v.len();
    &mut v[n - 1]
}

fn get_or_insert(m: &mut HashMap<u32, String>, k: u32) -> &String {
    if !m.contains_key(&k) {
        m.insert(k, k.to_string());
    }
    &m[&k]
}

fn count_then_insert(m: &mut HashMap<u32, usize>, k: u32) {
    let n = match m.get(&k) {
        Some(c) => *c,
        None => 0,
    };
    m.insert(k, n + 1);
}

fn conditional_continue(v: &mut Vec<Vec<i32>>) {
    let mut i = 0;
    while i < v.len() {
        let row = &v[i];
        if row.is_empty() {
            i += 1;
            continue;
        }
        let first = row[0];
        v[i].push(first);
        i += 1;
    }
    v.push(Vec::new());
}

fn swap_borrows(a: &mut i32, b: &mut i32) {
    let mut x = &mut *a;
    let mut y = &mut *b;
    for _ in 0..3 {
        *x += 1;
        let t = x;
        x = y;
        y = t;
    }
    *a += *b;
}

fn main() {
    let mut l = None;
    push_back(&mut l, 1);
    push_back(&mut l, 2);
    println!("{} {}", bump_all(&mut l), sum(&l));
    println!("{}", pop_all(&mut l));
    let mut v = vec![];
    *last_mut(&mut v) += 1;
    let mut m = HashMap::new();
    println!("{}", get_or_insert(&mut m, 3));
    let mut c = HashMap::new();
    count_then_insert(&mut c, 1);
    let mut rows = vec![vec![], vec![1]];
    conditional_continue(&mut rows);
    let (mut a, mut b) = (1, 2);
    swap_borrows(&mut a, &mut b);
    println!("{:?} {} {}", v, rows.len(), a);
}
