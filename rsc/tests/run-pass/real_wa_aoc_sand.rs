//@ milestone: M6
// WORKAROUND COPY of tests/ports/aoc_sand.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, R1 = 3.7.4, P16 = G53, P23 = G60.
// Remove it when tests/ports/aoc_sand.rs passes as written.
// aoc_sand: an Advent-of-Code-style simulation. Rock paths ("498,4 ->
// 498,6 -> 496,6") are parsed with iterator chains and windows over the
// points, drawn into a HashSet; sand falls from (500, 0) until it pours
// into the abyss (part 1), then with a floor until the source is blocked
// (part 2). A bounded grid version cross-checks part 1 and prints it.
use std::collections::HashSet;
use std::io::{self, Read};

type Point = (i32, i32);

fn parse_paths(input: &str) -> Result<Vec<Vec<Point>>, String> {
    let mut out = Vec::new();
    for (i, line) in input.lines().filter(|l| !l.trim().is_empty()).enumerate() {
        let mut path = Vec::new();
        for pair in line.split(" -> ") {
            let (x, y) = pair.trim().split_once(',').ok_or(format!("line {}: no comma in {:?}", i + 1, pair))?;
            let x = x.parse::<i32>().map_err(|e| format!("line {}: {}", i + 1, e))?;
            let y = y.parse::<i32>().map_err(|e| format!("line {}: {}", i + 1, e))?;
            path.push((x, y));
        }
        out.push(path);
    }
    Ok(out)
}

fn span(a: i32, b: i32) -> std::ops::Range<i32> {
    a.min(b)..a.max(b) + 1
}

fn rocks(paths: &[Vec<Point>]) -> HashSet<Point> {
    let mut set = HashSet::new();
    for path in paths {
        for k in 1..path.len() {
            let ((x1, y1), (x2, y2)) = (path[k - 1], path[k]);
            for x in span(x1, x2) {
                for y in span(y1, y2) {
                    set.insert((x, y));
                }
            }
        }
    }
    set
}

/// Drop one grain; Some(rest) where it stops, None if it falls past `abyss`.
fn drop_grain(blocked: &HashSet<Point>, floor: Option<i32>, abyss: i32) -> Option<Point> {
    let (mut x, mut y) = (500, 0);
    'fall: loop {
        if floor.is_none() && y > abyss {
            return None;
        }
        for dx in [0, -1, 1] {
            let next = (x + dx, y + 1);
            let on_floor = floor.map_or(false, |f| next.1 >= f);
            if !on_floor && !blocked.contains(&next) {
                x = next.0;
                y = next.1;
                continue 'fall;
            }
        }
        return Some((x, y));
    }
}

fn pour(rock: &HashSet<Point>, floor: Option<i32>) -> (usize, HashSet<Point>) {
    let abyss = rock.iter().map(|p| p.1).max().unwrap_or(0);
    let mut blocked = rock.clone();
    let mut sand = HashSet::new();
    while let Some(p) = drop_grain(&blocked, floor, abyss) {
        blocked.insert(p);
        sand.insert(p);
        if p == (500, 0) {
            break;
        }
    }
    (sand.len(), sand)
}

/// The same part 1 on a dense grid, as a cross-check.
struct Grid {
    x0: i32,
    w: usize,
    h: usize,
    cells: Vec<u8>,
}

impl Grid {
    fn new(rock: &HashSet<Point>) -> Grid {
        let x0 = rock.iter().map(|p| p.0).min().unwrap() - 1;
        let x1 = rock.iter().map(|p| p.0).max().unwrap() + 1;
        let h = rock.iter().map(|p| p.1).max().unwrap() as usize + 2;
        let w = (x1 - x0 + 1) as usize;
        let mut g = Grid { x0, w, h, cells: vec![b'.'; w * h] };
        for &(x, y) in rock {
            g.set(x, y, b'#');
        }
        g.set(500, 0, b'+');
        g
    }
    fn idx(&self, x: i32, y: i32) -> Option<usize> {
        let cx = x - self.x0;
        if cx < 0 || cx as usize >= self.w || y < 0 || y as usize >= self.h {
            None
        } else {
            Some(y as usize * self.w + cx as usize)
        }
    }
    fn set(&mut self, x: i32, y: i32, v: u8) {
        if let Some(i) = self.idx(x, y) {
            self.cells[i] = v;
        }
    }
    fn free(&self, x: i32, y: i32) -> Option<bool> {
        self.idx(x, y).map(|i| self.cells[i] == b'.' || self.cells[i] == b'+')
    }
    fn fill(&mut self) -> usize {
        let mut n = 0;
        'grain: loop {
            let (mut x, mut y) = (500, 0);
            loop {
                let mut moved = false;
                for dx in [0, -1, 1] {
                    match self.free(x + dx, y + 1) {
                        None => break 'grain,
                        Some(true) => {
                            x += dx;
                            y += 1;
                            moved = true;
                            break;
                        }
                        Some(false) => {}
                    }
                }
                if !moved {
                    break;
                }
            }
            self.set(x, y, b'o');
            n += 1;
            if (x, y) == (500, 0) {
                break;
            }
        }
        n
    }
}

impl std::fmt::Display for Grid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for row in (0..self.h).map(|r| &self.cells[r * self.w..(r + 1) * self.w]) {
            writeln!(f, "{}", std::str::from_utf8(row).unwrap())?;
        }
        Ok(())
    }
}

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let paths = match parse_paths(&input) {
        Ok(p) => p,
        Err(e) => {
            println!("bad input: {}", e);
            return;
        }
    };
    let rock = rocks(&paths);
    println!("{} paths, {} rock cells", paths.len(), rock.len());

    let (part1, sand) = pour(&rock, None);
    let floor = rock.iter().map(|p| p.1).max().unwrap() + 2;
    let (part2, _) = pour(&rock, Some(floor));
    println!("part 1: {} grains, part 2: {} grains", part1, part2);

    let mut grid = Grid::new(&rock);
    let dense = grid.fill();
    println!("grid check: {} ({})", dense, if dense == part1 { "agrees" } else { "DISAGREES" });
    print!("{}", grid);
    let lowest = sand.iter().max_by_key(|p| (p.1, -p.0)).unwrap();
    println!("lowest grain at {:?}", lowest);

    println!("{:?}", parse_paths("1,2 -> 3\n").err());
    println!("{:?}", parse_paths("1,x -> 3,4").err());
}
