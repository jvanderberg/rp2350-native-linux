//@ rank: 3
//@ item: BinaryHeap push and pop, Reverse for a min-heap (Dijkstra)
//@ src: std
use std::cmp::Reverse;
use std::collections::BinaryHeap;
fn main() {
    let mut h = BinaryHeap::new();
    for x in [3, 1, 4, 1, 5] { h.push(x); }
    println!("{:?} {}", h.peek(), h.len());
    while let Some(x) = h.pop() { print!("{x} "); }
    println!();
    let edges = vec![vec![(1, 4), (2, 1)], vec![(3, 1)], vec![(1, 2), (3, 5)], vec![]];
    let mut dist = vec![u32::MAX; 4];
    let mut pq = BinaryHeap::new();
    dist[0] = 0;
    pq.push(Reverse((0u32, 0usize)));
    while let Some(Reverse((d, u))) = pq.pop() {
        if d > dist[u] { continue; }
        for &(v, w) in &edges[u] {
            if d + w < dist[v] { dist[v] = d + w; pq.push(Reverse((dist[v], v))); }
        }
    }
    println!("{:?}", dist);
}
