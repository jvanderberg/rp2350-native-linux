//@ milestone: M6
// WORKAROUND COPY of tests/ports/aoc_maze.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P1 = G35, P2 = G36, P5 = G37, P6 = G43, P7 = G38.
// Remove it when tests/ports/aoc_maze.rs passes as written.
// aoc_maze: an Advent-of-Code-style grid puzzle. Read a maze from stdin
// ('#' wall, '.' open, 'S' start, 'E' end, digits are keys), find the
// shortest path with BFS, then the shortest tour that collects every key.
use std::collections::{HashMap, HashSet};
struct VecDeque<T> { v: Vec<T>, h: usize }
impl<T: Copy> VecDeque<T> { fn new() -> Self { VecDeque { v: Vec::new(), h: 0 } } fn from(v: Vec<T>) -> Self { VecDeque { v, h: 0 } } fn push_back(&mut self, x: T) { self.v.push(x); } fn pop_front(&mut self) -> Option<T> { if self.h < self.v.len() { self.h += 1; Some(self.v[self.h - 1]) } else { None } } }
use std::io::{self, Read};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Pos {
    r: usize,
    c: usize,
}

impl Pos {
    fn neighbors(self, rows: usize, cols: usize) -> Vec<Pos> {
        let dirs: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
        dirs.into_iter().filter_map(move |(dr, dc)| {
            let r = self.r as isize + dr;
            let c = self.c as isize + dc;
            if r >= 0 && c >= 0 && (r as usize) < rows && (c as usize) < cols {
                Some(Pos { r: r as usize, c: c as usize })
            } else {
                None
            }
        }).collect()
    }
}

struct Grid {
    cells: Vec<Vec<u8>>,
    rows: usize,
    cols: usize,
}

impl Grid {
    fn parse(s: &str) -> Grid {
        let cells: Vec<Vec<u8>> = s
            .lines()
            .filter(|l| !l.is_empty())
            .map(|l| l.bytes().collect())
            .collect();
        let rows = cells.len();
        let cols = cells[0].len();
        Grid { cells, rows, cols }
    }

    fn at(&self, p: Pos) -> u8 {
        self.cells[p.r][p.c]
    }

    fn find(&self, ch: u8) -> Option<Pos> {
        for (r, row) in self.cells.iter().enumerate() {
            if let Some(c) = row.iter().position(|&b| b == ch) {
                return Some(Pos { r, c });
            }
        }
        None
    }

    /// BFS distances from `from` to every reachable open cell.
    fn distances(&self, from: Pos) -> HashMap<Pos, usize> {
        let mut dist = HashMap::new();
        let mut queue = VecDeque::new();
        dist.insert(from, 0);
        queue.push_back(from);
        while let Some(p) = queue.pop_front() {
            let d = dist[&p];
            for n in p.neighbors(self.rows, self.cols) {
                if self.at(n) != b'#' && !dist.contains_key(&n) {
                    dist.insert(n, d + 1);
                    queue.push_back(n);
                }
            }
        }
        dist
    }

    fn path(&self, from: Pos, to: Pos) -> Option<Vec<Pos>> {
        let mut prev: HashMap<Pos, Pos> = HashMap::new();
        let mut seen = HashSet::new();
        let mut queue = VecDeque::from(vec![from]);
        seen.insert(from);
        while let Some(p) = queue.pop_front() {
            if p == to {
                let mut out = vec![to];
                let mut cur = to;
                while let Some(&q) = prev.get(&cur) {
                    out.push(q);
                    cur = q;
                }
                out.reverse();
                return Some(out);
            }
            for n in p.neighbors(self.rows, self.cols) {
                if self.at(n) != b'#' && seen.insert(n) {
                    prev.insert(n, p);
                    queue.push_back(n);
                }
            }
        }
        None
    }
}

fn permutations(items: &[usize]) -> Vec<Vec<usize>> {
    if items.len() <= 1 {
        return vec![items.to_vec()];
    }
    let mut out = Vec::new();
    for i in 0..items.len() {
        let mut rest = items.to_vec();
        let first = rest.remove(i);
        for mut p in permutations(&rest) {
            p.insert(0, first);
            out.push(p);
        }
    }
    out
}

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let grid = Grid::parse(&input);
    let start = grid.find(b'S').expect("no start");
    let end = grid.find(b'E').expect("no end");
    println!("grid {}x{}, start {:?}, end {:?}", grid.rows, grid.cols, start, end);

    match grid.path(start, end) {
        Some(path) => {
            println!("part 1: {} steps", path.len() - 1);
            let mut shown = grid.cells.clone();
            for p in &path[1..path.len() - 1] {
                if shown[p.r][p.c] == b'.' {
                    shown[p.r][p.c] = b'o';
                }
            }
            for row in &shown {
                println!("  {}", String::from_utf8_lossy(row));
            }
        }
        None => println!("part 1: unreachable"),
    }

    // Part 2: visit every key (in any order) from S, then reach E.
    let mut points: Vec<(u8, Pos)> = Vec::new();
    for (r, row) in grid.cells.iter().enumerate() {
        for (c, &b) in row.iter().enumerate() {
            if (b >= b'0' && b <= b'9') || b == b'S' || b == b'E' {
                points.push((b, Pos { r, c }));
            }
        }
    }
    points.sort();
    let index: HashMap<u8, usize> = points.iter().enumerate().map(|(i, &(b, _))| (b, i)).collect();
    let n = points.len();
    let mut table = vec![vec![usize::MAX; n]; n];
    for (i, &(_, p)) in points.iter().enumerate() {
        let d = grid.distances(p);
        for (j, &(_, q)) in points.iter().enumerate() {
            if let Some(&k) = d.get(&q) {
                table[i][j] = k;
            }
        }
    }
    let keys: Vec<usize> = points
        .iter()
        .filter(|(b, _)| *b >= b'0' && *b <= b'9')
        .map(|(b, _)| index[b])
        .collect();
    let (s, e) = (index[&b'S'], index[&b'E']);
    let best = permutations(&keys)
        .into_iter()
        .map(|order| {
            let mut total = 0;
            let mut at = s;
            for &k in order.iter().chain([e].iter()) {
                total += table[at][k];
                at = k;
            }
            (total, order)
        })
        .min()
        .unwrap();
    let names: Vec<String> = best.1.iter().map(|&i| (points[i].0 as char).to_string()).collect();
    println!("part 2: {} steps via {}", best.0, names.iter().fold(String::new(), |acc, s| if acc.is_empty() { s.clone() } else { acc + " -> " + s }));
}
