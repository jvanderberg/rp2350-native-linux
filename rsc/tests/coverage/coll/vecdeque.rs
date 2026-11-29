//@ rank: 2
//@ item: VecDeque push_back, push_front, pop_front (a BFS)
//@ src: std
use std::collections::VecDeque;
fn main() {
    let mut q = VecDeque::new();
    q.push_back(1);
    q.push_back(2);
    q.push_front(0);
    println!("{:?} {:?} {:?}", q, q.front(), q.back());
    let grid = ["..#", "...", "#.."];
    let mut dist = vec![vec![-1; 3]; 3];
    let mut bfs = VecDeque::from([(0usize, 0usize)]);
    dist[0][0] = 0;
    while let Some((r, c)) = bfs.pop_front() {
        let d = dist[r][c];
        for (dr, dc) in [(0i32, 1i32), (1, 0), (0, -1), (-1, 0)] {
            let (nr, nc) = (r as i32 + dr, c as i32 + dc);
            if nr < 0 || nc < 0 || nr >= 3 || nc >= 3 { continue; }
            let (nr, nc) = (nr as usize, nc as usize);
            if grid[nr].as_bytes()[nc] == b'#' || dist[nr][nc] >= 0 { continue; }
            dist[nr][nc] = d + 1;
            bfs.push_back((nr, nc));
        }
    }
    println!("{:?} {:?}", dist, q.pop_back());
}
