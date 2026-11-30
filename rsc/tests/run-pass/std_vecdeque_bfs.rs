//@ milestone: M6
//@ std-lite: oracle-only
// G36: VecDeque, as a BFS over a small maze uses it, plus both ends,
// Index, contains, iter, Debug, From<Vec> and collect.
use std::collections::VecDeque;

fn bfs(grid: &[&str], start: (usize, usize)) -> Vec<Vec<i32>> {
    let h = grid.len();
    let w = grid[0].len();
    let mut dist = vec![vec![-1; w]; h];
    let mut q = VecDeque::new();
    dist[start.0][start.1] = 0;
    q.push_back(start);
    while let Some((r, c)) = q.pop_front() {
        let d = dist[r][c];
        let mut next = Vec::new();
        if r > 0 { next.push((r - 1, c)); }
        if r + 1 < h { next.push((r + 1, c)); }
        if c > 0 { next.push((r, c - 1)); }
        if c + 1 < w { next.push((r, c + 1)); }
        for (nr, nc) in next {
            if grid[nr].as_bytes()[nc] == b'.' && dist[nr][nc] < 0 {
                dist[nr][nc] = d + 1;
                q.push_back((nr, nc));
            }
        }
    }
    dist
}

fn main() {
    let grid = ["..#.", ".##.", "....", "#.#."];
    for row in bfs(&grid, (0, 0)) {
        println!("{:?}", row);
    }
    let mut d: VecDeque<i32> = VecDeque::with_capacity(3);
    for i in 0..5 {
        if i % 2 == 0 { d.push_back(i) } else { d.push_front(i) }
    }
    println!("{:?} {} {} {:?} {:?}", d, d.len(), d.capacity(), d.front(), d.back());
    println!("{} {} {} {:?}", d[0], d[4], d.contains(&2), d.get(5));
    let s: i32 = d.iter().sum();
    let r: Vec<&i32> = d.iter().rev().collect();
    println!("{} {:?}", s, r);
    let (b, f) = (d.pop_back(), d.pop_front());
    println!("{:?} {:?}", b, f);
    let mut total = 0;
    for x in &d {
        total += *x;
    }
    d.clear();
    println!("{} {:?} {}", total, d, d.is_empty());
    println!("{:?}", d.pop_front());
    let v: VecDeque<String> = VecDeque::from(vec![String::from("a"), String::from("b")]);
    let c: VecDeque<u8> = (1..4).collect();
    println!("{:?} {} {:?} {}", v, v.capacity(), c, c.capacity());
}
