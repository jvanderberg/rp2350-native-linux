//@ milestone: M6
// WORKAROUND COPY of tests/ports/life.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P7 = G38, P22 = G58, P23 = G60.
// Remove it when tests/ports/life.rs passes as written.
// life: a port of extras/games/life.c (Conway's Game of Life on a wrapping
// grid, two cells per character with half blocks, redrawing only the
// characters that changed). The terminal parts are replaced by a scripted
// key stream and a text "screen", so the run is deterministic:
//   life --script KEYS W H   plays KEYS (life.c's key bindings; '.' runs
//                            one frame) on a W x H grid and prints frames
//   life -b N                life.c's benchmark: N generations, 128x128
//@ run-args: --script 3hhhhhhhhkkkkk1llllllllllllllllljjjjjjjjj2p........................p.n.n.r..........c.4.p............ 40 24
use std::env;
use std::fmt::Write as _;
use std::process;

const CURSOR_BIT: u8 = 4;
const STALE: u8 = 0xff;
const GAP_MAX: usize = 4;

struct Pattern {
    key: char,
    rows: Vec<&'static str>,
}

fn patterns() -> Vec<Pattern> { vec![
    Pattern { key: '1', rows: vec![".#.", "..#", "###"] },
    Pattern { key: '2', rows: vec![".#..#", "#....", "#...#", "####."] },
    Pattern { key: '3', rows: vec![".##", "##.", ".#."] },
    Pattern { key: '4', rows: vec![".#.....", "...#...", "##..###"] },
    Pattern {
        key: '5',
        rows: vec![
            "..###...###..", ".............", "#....#.#....#", "#....#.#....#", "#....#.#....#",
            "..###...###..", ".............", "..###...###..", "#....#.#....#", "#....#.#....#",
            "#....#.#....#", ".............", "..###...###..",
        ],
    },
    Pattern {
        key: '6',
        rows: vec![
            "........................#...........",
            "......................#.#...........",
            "............##......##............##",
            "...........#...#....##............##",
            "##........#.....#...##..............",
            "##........#...#.##....#.#...........",
            "..........#.....#.......#...........",
            "...........#...#....................",
            "............##......................",
        ],
    },
] }

fn half(i: usize) -> &'static str { [" ", "\u{2580}", "\u{2584}", "\u{2588}"][i] }

struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
}

struct Life {
    w: usize,
    h: usize,
    grid: Vec<u8>,
    next: Vec<u8>,
    colsum: Vec<u8>,
    generation: u64,
    pop: usize,
    rng: Rng,
}

impl Life {
    fn new(w: usize, h: usize, seed: u32) -> Life {
        Life {
            w,
            h,
            grid: vec![0; w * h],
            next: vec![0; w * h],
            colsum: vec![0; w],
            generation: 0,
            pop: 0,
            rng: Rng(seed),
        }
    }

    fn count_pop(&mut self) {
        self.pop = self.grid.iter().map(|&c| c as usize).sum();
    }

    fn step(&mut self) {
        let (w, h) = (self.w, self.h);
        let mut p = 0;
        for y in 0..h {
            let up = ((y + h - 1) % h) * w;
            let mid = y * w;
            let dn = ((y + 1) % h) * w;
            for x in 0..w {
                self.colsum[x] = self.grid[up + x] + self.grid[mid + x] + self.grid[dn + x];
            }
            // t counts the 3x3 block, the cell itself included
            for x in 0..w {
                let l = if x > 0 { x - 1 } else { w - 1 };
                let r = if x + 1 < w { x + 1 } else { 0 };
                let t = self.colsum[l] + self.colsum[x] + self.colsum[r];
                let alive = t == 3 || (t == 4 && self.grid[mid + x] != 0);
                self.next[mid + x] = alive as u8;
                p += alive as usize;
            }
        }
        std::mem::swap(&mut self.grid, &mut self.next);
        self.pop = p;
        self.generation += 1;
    }

    fn randomize(&mut self) {
        for i in 0..self.grid.len() {
            self.grid[i] = (self.rng.next() % 100 < 30) as u8;
        }
        self.generation = 0;
        self.count_pop();
    }

    fn clear(&mut self) {
        self.grid.iter_mut().for_each(|c| *c = 0);
        self.generation = 0;
        self.pop = 0;
    }

    fn stamp(&mut self, pat: &Pattern, ox: usize, oy: usize) {
        for (r, row) in pat.rows.iter().enumerate() {
            for (c, ch) in row.bytes().enumerate() {
                let i = ((oy + r) % self.h) * self.w + (ox + c) % self.w;
                self.grid[i] = (ch == b'#') as u8;
            }
        }
        self.count_pop();
    }

    fn toggle(&mut self, x: usize, y: usize) {
        let i = y * self.w + x;
        self.grid[i] ^= 1;
        self.count_pop();
    }
}

/// The "terminal": a character grid that remembers what it shows, so only
/// changed characters are emitted, as life.c does with escape sequences.
struct Screen {
    cols: usize,
    rows: usize,
    shown: Vec<u8>,
    bytes_sent: usize,
    cursor_moves: usize,
}

impl Screen {
    fn new(cols: usize, rows: usize) -> Screen {
        Screen { cols, rows, shown: vec![STALE; cols * rows], bytes_sent: 0, cursor_moves: 0 }
    }

    /// Redraw the grid; returns the number of characters that changed.
    fn draw(&mut self, life: &Life, cx: usize, cy: usize) -> usize {
        let mut changed = 0;
        let mut row = vec![0u8; self.cols];
        for ty in 0..self.rows {
            for (tx, slot) in row.iter_mut().enumerate() {
                let top = life.grid[(2 * ty) * life.w + tx];
                let bot = life.grid[(2 * ty + 1) * life.w + tx];
                let mut v = top | (bot << 1);
                if tx == cx && ty == cy / 2 {
                    v |= CURSOR_BIT;
                }
                *slot = v;
            }
            let mut x = 0;
            let mut last_end: Option<usize> = None;
            while x < self.cols {
                let at = ty * self.cols + x;
                if self.shown[at] == row[x] {
                    x += 1;
                    continue;
                }
                match last_end {
                    Some(end) if x - end <= GAP_MAX => {
                        // cheaper to rewrite the unchanged gap than to jump
                        self.bytes_sent += (x - end) * 3;
                    }
                    _ => self.cursor_moves += 1,
                }
                self.shown[at] = row[x];
                self.bytes_sent += half((row[x] & 3) as usize).len();
                changed += 1;
                x += 1;
                last_end = Some(x);
            }
        }
        changed
    }

    fn text(&self) -> String {
        let mut s = String::new();
        for ty in 0..self.rows {
            for tx in 0..self.cols {
                let v = self.shown[ty * self.cols + tx];
                s.push_str(if v & CURSOR_BIT != 0 { "@" } else { half((v & 3) as usize) });
            }
            s.push('\n');
        }
        s
    }
}

fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

fn script(keys: &str, cols: usize, rows: usize) {
    let mut life = Life::new(cols, rows * 2, 12345);
    let mut screen = Screen::new(cols, rows);
    let (mut cx, mut cy) = (life.w / 2, life.h / 2);
    let pats = patterns();
    life.stamp(&pats[2], cx - 1, cy - 1);
    let mut running = false;
    let mut frames = 0;
    let mut log = String::new();
    for key in keys.chars() {
        match key {
            'h' => cx = (cx + life.w - 1) % life.w,
            'l' => cx = (cx + 1) % life.w,
            'k' => cy = (cy + life.h - 1) % life.h,
            'j' => cy = (cy + 1) % life.h,
            ' ' => life.toggle(cx, cy),
            'p' => running = !running,
            'n' => life.step(),
            'r' => life.randomize(),
            'c' => life.clear(),
            '1'..='6' => {
                let pat = pats.iter().find(|p| p.key == key).expect("pattern");
                life.stamp(pat, cx, cy);
            }
            '.' => {
                if running {
                    life.step();
                }
                let changed = screen.draw(&life, cx, cy);
                frames += 1;
                let _ = write!(log, "{}:{}/{} ", life.generation, life.pop, changed);
            }
            other => {
                eprintln!("life: unknown key {:?}", other);
                process::exit(2);
            }
        }
    }
    println!("{} frames, generation {}, population {}", frames, life.generation, life.pop);
    let items: Vec<String> = log.split_whitespace().map(|s| s.to_string()).collect();
    let mut i = 0;
    while i < items.len() {
        let end = (i + 8).min(items.len());
        println!("  {}", join(&items[i..end], " "));
        i = end;
    }
    println!("sent {} bytes, {} cursor moves", screen.bytes_sent, screen.cursor_moves);
    print!("{}", screen.text());
    println!("grid hash {:016x}", fnv(&life.grid));
}

fn bench(gens: u64) {
    let mut life = Life::new(128, 128, 0x2545f491);
    life.randomize();
    for _ in 0..gens {
        life.step();
    }
    println!("{} generations on 128x128: population {}", gens, life.pop);
}

fn main() {
    let args: Vec<String> = env::args().collect();
    match args.iter().map(|s| s.as_str()).collect::<Vec<_>>()[1..] {
        ["-b", n] => bench(n.parse().unwrap_or(100)),
        ["--script", keys, w, h] => {
            let w: usize = w.parse().expect("width");
            let h: usize = h.parse().expect("height");
            script(keys, w, h);
        }
        _ => {
            eprintln!("usage: life [-b GENERATIONS | --script KEYS W H]");
            process::exit(2);
        }
    }
}
fn join(v: &[String], sep: &str) -> String { let mut o = String::new(); for (i, s) in v.iter().enumerate() { if i > 0 { o.push_str(sep); } o.push_str(s); } o }
