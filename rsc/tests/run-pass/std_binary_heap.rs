//@ milestone: M6
//@ std-lite: oracle-only
// G79: BinaryHeap: push, pop, peek, peek_mut (and PeekMut::pop), a
// min-heap through Reverse, From<Vec>, collect, extend, append, retain,
// into_sorted_vec, into_vec, drain, iter and Debug in alloc's heap order,
// Dijkstra on a small graph.
use std::cmp::Reverse;
use std::collections::binary_heap::PeekMut;
use std::collections::BinaryHeap;

fn dijkstra(adj: &Vec<Vec<(usize, u32)>>, from: usize) -> Vec<u32> {
    // (`!0`: G14)
    let mut dist = vec![!0u32; adj.len()];
    let mut q = BinaryHeap::new();
    dist[from] = 0;
    q.push(Reverse((0u32, from)));
    while let Some(Reverse((d, u))) = q.pop() {
        if d > dist[u] {
            continue;
        }
        for &(v, w) in &adj[u] {
            let nd = d + w;
            if nd < dist[v] {
                dist[v] = nd;
                q.push(Reverse((nd, v)));
            }
        }
    }
    dist
}

fn main() {
    let mut h = BinaryHeap::new();
    for x in [5, 1, 8, 3, 9, 2, 8] {
        h.push(x);
    }
    println!("{:?} {} {:?}", h, h.len(), h.peek());
    println!("{:?} {:?} {:?}", h.pop(), h.pop(), h);
    if let Some(mut top) = h.peek_mut() {
        *top = 0;
    }
    println!("{:?} {:?}", h, h.peek());
    if let Some(top) = h.peek_mut() {
        println!("popped {}", PeekMut::pop(top));
    }
    println!("{:?}", h);
    // From<Vec>, collect, extend, append
    let v: BinaryHeap<i32> = BinaryHeap::from(vec![3, 1, 4, 1, 5, 9, 2, 6]);
    let c: BinaryHeap<i32> = "31415926".chars().map(|ch| ch as i32 - 48).collect();
    println!("{:?} {:?}", v, c);
    let mut e = v.clone();
    e.extend(vec![7, 0, 10]);
    println!("{:?}", e);
    let mut a = BinaryHeap::from(vec![100, 50]);
    let mut b = e.clone();
    a.append(&mut b);
    println!("{:?} {} {}", a, a.len(), b.is_empty());
    a.retain(|&x| x % 2 == 0);
    println!("{:?}", a);
    println!("{:?}", a.clone().into_sorted_vec());
    println!("{:?} {:?}", a.iter().max(), a.iter().rev().next());
    let total: i32 = a.iter().sum();
    let back: Vec<i32> = a.clone().into_vec();
    println!("{} {:?}", total, back);
    let drained: Vec<i32> = a.drain().collect();
    println!("{:?} {} {:?}", drained, a.len(), a.pop());
    // a min-heap of pairs
    let mut m = BinaryHeap::new();
    for (i, w) in ["pear", "fig", "apple", "kiwi"].iter().enumerate() {
        m.push(Reverse((w.len(), i)));
    }
    let mut order = Vec::new();
    while let Some(Reverse((len, i))) = m.pop() {
        order.push((len, i));
    }
    println!("{:?}", order);
    // Dijkstra
    let adj = vec![
        vec![(1, 7), (2, 9), (5, 14)],
        vec![(0, 7), (2, 10), (3, 15)],
        vec![(0, 9), (1, 10), (3, 11), (5, 2)],
        vec![(1, 15), (2, 11), (4, 6)],
        vec![(3, 6), (5, 9)],
        vec![(0, 14), (2, 2), (4, 9)],
    ];
    println!("{:?}", dijkstra(&adj, 0));
    let empty: BinaryHeap<u8> = BinaryHeap::new();
    println!("{:?} {:?} {}", empty, empty.peek(), empty.is_empty());
}
