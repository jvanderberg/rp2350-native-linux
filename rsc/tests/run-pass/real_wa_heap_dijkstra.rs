//@ milestone: M6
// WORKAROUND COPY of tests/ports/heap_dijkstra.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P7 = G38, P9 = G42, P25 = G62.
// Remove it when tests/ports/heap_dijkstra.rs passes as written.
// heap_dijkstra: a binary heap written by hand (generic over T: Ord, a
// max-heap like std's, with Reverse for a min-heap), heapsort, a k-way
// merge, and Dijkstra's shortest paths on a weighted graph read from text.
use std::cmp::Ordering;
#[derive(Debug, PartialEq, Eq)]
struct Reverse<T>(T);
impl<T: PartialOrd> PartialOrd for Reverse<T> { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { o.0.partial_cmp(&self.0) } }
impl<T: Ord> Ord for Reverse<T> { fn cmp(&self, o: &Self) -> Ordering { o.0.cmp(&self.0) } }
use std::collections::HashMap;
use std::fmt::Debug;

pub struct Heap<T> {
    data: Vec<T>,
}

impl<T: Ord> Heap<T> {
    pub fn new() -> Self {
        Heap { data: Vec::new() }
    }

    pub fn from_vec(mut data: Vec<T>) -> Self {
        let n = data.len();
        for i in (0..n / 2).rev() {
            Self::sift_down_range(&mut data, i, n);
        }
        Heap { data }
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn peek(&self) -> Option<&T> {
        self.data.first()
    }

    pub fn push(&mut self, x: T) {
        self.data.push(x);
        let mut i = self.data.len() - 1;
        while i > 0 {
            let parent = (i - 1) / 2;
            if self.data[i] <= self.data[parent] {
                break;
            }
            self.data.swap(i, parent);
            i = parent;
        }
    }

    pub fn pop(&mut self) -> Option<T> {
        let last = self.data.pop()?;
        if self.data.is_empty() {
            return Some(last);
        }
        let top = std::mem::replace(&mut self.data[0], last);
        let n = self.data.len();
        Self::sift_down_range(&mut self.data, 0, n);
        Some(top)
    }

    fn sift_down_range(data: &mut [T], mut i: usize, end: usize) {
        loop {
            let l = 2 * i + 1;
            let r = l + 1;
            let mut big = i;
            if l < end && data[l] > data[big] {
                big = l;
            }
            if r < end && data[r] > data[big] {
                big = r;
            }
            if big == i {
                return;
            }
            data.swap(i, big);
            i = big;
        }
    }

    pub fn into_sorted_vec(mut self) -> Vec<T> {
        let mut end = self.data.len();
        while end > 1 {
            end -= 1;
            self.data.swap(0, end);
            Self::sift_down_range(&mut self.data, 0, end);
        }
        self.data
    }
}

impl<T: Ord> Extend<T> for Heap<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        for x in iter {
            self.push(x);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct State {
    cost: u32,
    node: usize,
}

// Order by cost, reversed, so the max-heap pops the cheapest first; ties
// by node so the order is total.
impl Ord for State {
    fn cmp(&self, other: &Self) -> Ordering {
        match other.cost.cmp(&self.cost) { Ordering::Equal => self.node.cmp(&other.node), o => o }
    }
}

impl PartialOrd for State {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

struct Graph {
    names: Vec<String>,
    adj: Vec<Vec<(usize, u32)>>,
}

impl Graph {
    fn parse(text: &str) -> Graph {
        let mut index: HashMap<String, usize> = HashMap::new();
        let mut g = Graph { names: Vec::new(), adj: Vec::new() };
        let mut id = |g: &mut Graph, name: &str| -> usize {
            *index.entry(name.to_string()).or_insert_with(|| {
                g.names.push(name.to_string());
                g.adj.push(Vec::new());
                g.names.len() - 1
            })
        };
        for line in text.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if let [a, b, w] = parts[..] {
                let (a, b) = (id(&mut g, a), id(&mut g, b));
                let w: u32 = w.parse().expect("weight");
                g.adj[a].push((b, w));
                g.adj[b].push((a, w));
            }
        }
        g
    }

    fn dijkstra(&self, src: usize) -> (Vec<Option<u32>>, Vec<Option<usize>>) {
        let n = self.names.len();
        let mut dist: Vec<Option<u32>> = vec![None; n];
        let mut prev = vec![None; n];
        let mut heap = Heap::new();
        dist[src] = Some(0);
        heap.push(State { cost: 0, node: src });
        let mut pops = 0;
        while let Some(State { cost, node }) = heap.pop() {
            pops += 1;
            if let Some(d) = dist[node] {
                if cost > d {
                    continue;
                }
            }
            for &(next, w) in &self.adj[node] {
                let nc = cost + w;
                if dist[next].map_or(true, |d| nc < d) {
                    dist[next] = Some(nc);
                    prev[next] = Some(node);
                    heap.push(State { cost: nc, node: next });
                }
            }
        }
        println!("  ({} pops)", pops);
        (dist, prev)
    }

    fn path(&self, prev: &[Option<usize>], to: usize) -> String {
        let mut nodes = vec![to];
        let mut cur = to;
        while let Some(p) = prev[cur] {
            nodes.push(p);
            cur = p;
        }
        let v = nodes.iter().rev().map(|&i| self.names[i].as_str()).collect::<Vec<_>>();
        join(&v, " > ")
    }
}

fn merge_sorted<T: Ord + Copy + Debug>(lists: &[Vec<T>]) -> Vec<T> {
    let mut heap = Heap::new();
    for (i, l) in lists.iter().enumerate() {
        if let Some(&x) = l.first() {
            heap.push(Reverse((x, i, 0usize)));
        }
    }
    let mut out = Vec::new();
    while let Some(Reverse((x, i, j))) = heap.pop() {
        out.push(x);
        if let Some(&y) = lists[i].get(j + 1) {
            heap.push(Reverse((y, i, j + 1)));
        }
    }
    out
}

fn main() {
    let mut h = Heap::new();
    h.extend([5, 1, 8, 3, 9, 2, 7]);
    println!("len {} peek {:?}", h.len(), h.peek());
    let mut popped = Vec::new();
    while let Some(x) = h.pop() {
        popped.push(x);
    }
    println!("popped {:?}, empty {}", popped, h.is_empty());

    let mut seed = 42u32;
    let mut noise: Vec<u32> = (0..40)
        .map(|_| {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            (seed >> 16) % 1000
        })
        .collect();
    let sorted = Heap::from_vec(noise.clone()).into_sorted_vec();
    noise.sort_unstable();
    println!("heapsort ok: {} first {:?} last {:?}", sorted == noise, &sorted[..5], &sorted[35..]);

    let words = vec!["pear", "fig", "apple", "kiwi", "banana"];
    let mut by_len: Heap<(usize, &str)> = words.iter().map(|w| (w.len(), *w)).fold(Heap::new(), |mut h, x| {
        h.push(x);
        h
    });
    print!("longest first:");
    while let Some((n, w)) = by_len.pop() {
        print!(" {}({})", w, n);
    }
    println!();

    let mut mins = Heap::new();
    for x in [4, -2, 9, 0] {
        mins.push(Reverse(x));
    }
    println!("min {:?}", mins.pop().map(|Reverse(x)| x));

    println!("merged {:?}", merge_sorted(&[vec![1, 4, 9], vec![2, 3, 10, 11], vec![], vec![0, 5]]));

    let g = Graph::parse(
        "home market 4\nhome school 2\nschool market 1\nmarket park 5\nschool library 8\n\
         library park 2\npark river 3\nlibrary river 6\nisland ferry 1\n",
    );
    let home = g.names.iter().position(|n| n == "home").unwrap();
    let (dist, prev) = g.dijkstra(home);
    let mut rows: Vec<(usize, Option<u32>)> = dist.iter().copied().enumerate().collect();
    rows.sort_by_key(|&(i, d)| (d.is_none(), d, g.names[i].clone()));
    for (i, d) in rows {
        match d {
            Some(d) => println!("{:>8} {:>3}  {}", g.names[i], d, g.path(&prev, i)),
            None => println!("{:>8}   -  unreachable", g.names[i]),
        }
    }
}
fn join(v: &[&str], sep: &str) -> String { let mut o = String::new(); for (i, s) in v.iter().enumerate() { if i > 0 { o.push_str(sep); } o.push_str(s); } o }
