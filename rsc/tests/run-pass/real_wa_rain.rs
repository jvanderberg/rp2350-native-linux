//@ milestone: M6
// WORKAROUND COPY of tests/ports/rain.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P4 = G41, P7 = G38, K1 = G34.
// Remove it when tests/ports/rain.rs passes as written.
// rain: a port of extras/games/rain.c, the falling-glyph "digital rain".
// The simulation is rain.c's (fixed-point drops, two per column, fading
// trails, shimmer); output goes through a small Terminal trait. Here the
// terminal is a recorder that keeps the escape stream and a model of the
// screen, and the clock is a frame counter, so a run is deterministic:
//   rain [-a] FRAMES COLS ROWS [SEED]
//@ run-args: 60 48 16 7
use std::env;
use std::fmt::Write as _;

const DROPS: usize = 2; // drops that can share one column

const THEMES: [[u8; 9]; 5] = [
    [22, 22, 28, 28, 34, 40, 46, 120, 231],   // green
    [17, 18, 19, 25, 31, 38, 45, 159, 231],   // ice
    [52, 52, 88, 124, 160, 196, 203, 217, 231], // red
    [53, 54, 55, 91, 127, 165, 171, 219, 231], // violet
    [58, 94, 130, 136, 172, 178, 214, 229, 231], // amber
];

const HINT: &str = " c colour   + - speed   space pause   any other key quits ";

/// A drop's head position and speed are in 1/256ths of a row.
#[derive(Debug, Clone, Copy, Default)]
struct Drop {
    y: i32,
    speed: i32,
    active: bool,
    wait: i32, // frames until it may respawn
}

trait Terminal {
    fn goto(&mut self, row: usize, col: usize);
    fn fg(&mut self, color: u8);
    fn put(&mut self, s: &str);
    fn reset(&mut self);
    fn flush(&mut self);
}

/// Records the stream rain.c would send, and what the screen then shows.
struct Recorder {
    stream: String,
    frames: Vec<usize>,
    screen: Vec<Vec<char>>,
    row: usize,
    col: usize,
}

impl Recorder {
    fn new(cols: usize, rows: usize) -> Self {
        Recorder { stream: String::new(), frames: Vec::new(), screen: vec![vec![' '; cols]; rows], row: 0, col: 0 }
    }
}

impl Terminal for Recorder {
    fn goto(&mut self, row: usize, col: usize) {
        write!(self.stream, "\x1b[{};{}H", row, col).unwrap();
        self.row = row - 1;
        self.col = col - 1;
    }
    fn fg(&mut self, color: u8) {
        write!(self.stream, "\x1b[38;5;{}m", color).unwrap();
    }
    fn put(&mut self, s: &str) {
        self.stream.push_str(s);
        for ch in s.chars() {
            if let Some(cell) = self.screen.get_mut(self.row).and_then(|r| r.get_mut(self.col)) {
                *cell = ch;
            }
            self.col += 1;
        }
    }
    fn reset(&mut self) {
        self.stream.push_str("\x1b[0m");
    }
    fn flush(&mut self) {
        let total: usize = self.frames.iter().sum();
        self.frames.push(self.stream.len() - total);
    }
}

struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u32) as usize
    }
}

/// Row of a fixed-point position, rounding toward minus infinity.
fn row_of(y: i32) -> i32 {
    if y >= 0 {
        y >> 8
    } else {
        -((-y + 255) >> 8)
    }
}

fn build_glyphs(ascii: bool) -> Vec<String> {
    let extra = if ascii { "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ$%&*+=<>:;?" } else { "0123456789:.=*+-<>|" };
    let mut glyphs = Vec::new();
    if !ascii {
        // Half-width katakana, U+FF66..U+FF9D.
        for cp in 0xFF66u32..0xFF9E {
            let b = [((cp >> 12) | 0xE0) as u8, (((cp >> 6) & 0x3F) | 0x80) as u8, ((cp & 0x3F) | 0x80) as u8];
            glyphs.push(String::from_utf8(b.to_vec()).unwrap());
        }
    }
    glyphs.extend(extra.chars().map(|c| c.to_string()));
    glyphs
}

struct Rain {
    cols: usize,
    rows: usize,
    level: Vec<u8>, // brightness 0..255 per cell
    glyph: Vec<u8>, // glyph index per cell
    head: Vec<bool>,
    decay: Vec<u8>, // fade rate per column
    shown: Vec<u32>, // what the terminal currently shows
    drops: Vec<Drop>,
    glyphs: Vec<String>,
    theme: usize,
    speed_pct: i32,
    rng: Rng,
}

impl Rain {
    fn new(cols: usize, rows: usize, ascii: bool, seed: u32) -> Rain {
        let n = cols * rows;
        let mut r = Rain {
            cols,
            rows,
            level: vec![0; n],
            glyph: vec![0; n],
            head: vec![false; n],
            decay: vec![0; cols],
            shown: vec![0; n],
            drops: vec![Drop::default(); cols * DROPS],
            glyphs: build_glyphs(ascii),
            theme: 0,
            speed_pct: 100,
            rng: Rng(seed | 1),
        };
        // Start mid-storm: first drops are already spread above the screen.
        for c in 0..cols {
            r.spawn(c * DROPS, c);
            r.drops[c * DROPS].y = -(r.rng.below(rows * 256) as i32);
            let wait = r.rng.below(rows * 2) as i32;
            let d1 = &mut r.drops[c * DROPS + 1];
            d1.active = false;
            d1.wait = wait;
        }
        r
    }

    fn spawn(&mut self, d: usize, c: usize) {
        let y = -((self.rng.next() % (4 * 256)) as i32);
        let speed = 48 + (self.rng.next() % 208) as i32; // 0.2 .. 1 row per frame
        self.drops[d] = Drop { y, speed, active: true, wait: 0 };
        self.decay[c] = 5 + (self.rng.next() % 16) as u8; // trail length
    }

    fn update(&mut self) {
        // Fade every lit cell.
        for (i, lv) in self.level.iter_mut().enumerate() {
            let d = self.decay[i % self.cols];
            *lv = lv.saturating_sub(d);
        }
        // Move drops; each row a head enters gets a fresh bright glyph.
        for c in 0..self.cols {
            for k in 0..DROPS {
                let di = c * DROPS + k;
                let other = self.drops[c * DROPS + (1 - k)];
                if !self.drops[di].active {
                    if self.drops[di].wait > 0 {
                        self.drops[di].wait -= 1;
                    } else if !other.active || row_of(other.y) > self.rows as i32 / 2 {
                        self.spawn(di, c);
                    }
                    continue;
                }
                let d = &mut self.drops[di];
                let old = row_of(d.y);
                d.y += d.speed * self.speed_pct / 100;
                let now = row_of(d.y);
                for r in (old + 1)..(now + 1) {
                    if r >= 0 && (r as usize) < self.rows {
                        let i = r as usize * self.cols + c;
                        self.level[i] = 255;
                        self.glyph[i] = self.rng.below(self.glyphs.len()) as u8;
                    }
                }
                if now >= self.rows as i32 {
                    let wait = self.rng.below(self.rows * 2) as i32;
                    let d = &mut self.drops[di];
                    d.active = false;
                    d.wait = wait;
                }
            }
        }
        // Shimmer: a few lit glyphs change on every frame.
        for _ in 0..self.cols / 3 {
            let idx = self.rng.below(self.rows * self.cols);
            if self.level[idx] != 0 {
                self.glyph[idx] = self.rng.below(self.glyphs.len()) as u8;
            }
        }
    }

    fn render<T: Terminal>(&mut self, term: &mut T, show_hint: bool) {
        let pal = &THEMES[self.theme];
        let (mut cur_r, mut cur_c, mut cur_fg) = (usize::MAX, usize::MAX, None);
        self.head.iter_mut().for_each(|h| *h = false);
        for (i, d) in self.drops.iter().enumerate() {
            let r = row_of(d.y);
            if d.active && r >= 0 && (r as usize) < self.rows {
                self.head[r as usize * self.cols + i / DROPS] = true;
            }
        }
        for r in 0..self.rows {
            for c in 0..self.cols {
                let i = r * self.cols + c;
                if show_hint && r == self.rows - 1 && c < HINT.len() {
                    continue;
                }
                let (code, color) = if self.level[i] != 0 {
                    let color = if self.head[i] { pal[8] } else { pal[(self.level[i] >> 5) as usize] };
                    ((color as u32) << 8 | (self.glyph[i] as u32 + 1), color)
                } else {
                    (0, 0)
                };
                if self.shown[i] == code {
                    continue;
                }
                if r != cur_r || c != cur_c {
                    term.goto(r + 1, c + 1);
                }
                if code == 0 {
                    term.put(" ");
                } else {
                    if cur_fg != Some(color) {
                        term.fg(color);
                        cur_fg = Some(color);
                    }
                    term.put(&self.glyphs[self.glyph[i] as usize]);
                }
                self.shown[i] = code;
                cur_r = r;
                cur_c = c + 1;
            }
        }
        if show_hint && self.cols >= HINT.len() {
            term.goto(self.rows, 1);
            term.put("\x1b[38;5;250;48;5;236m");
            term.put(HINT);
            term.reset();
        }
        term.flush();
    }
}

fn main() {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let ascii = args.first().map(|a| a == "-a").unwrap_or(false);
    if ascii {
        args.remove(0);
    }
    let num = |i: usize, default: u32| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(default);
    let (frames, cols, rows, seed) = (num(0, 40), num(1, 40) as usize, num(2, 12) as usize, num(3, 1));

    let mut rain = Rain::new(cols, rows, ascii, seed);
    let mut term = Recorder::new(cols, rows);
    println!("{} glyphs, first {:?}, last {:?}", rain.glyphs.len(), rain.glyphs[0], rain.glyphs.last().unwrap());
    for f in 0..frames {
        // A scripted user: change theme, speed up, slow down.
        match f {
            20 => rain.theme = (rain.theme + 1) % THEMES.len(),
            30 => rain.speed_pct = (rain.speed_pct + 25).min(400),
            45 => rain.speed_pct = (rain.speed_pct - 50).max(25),
            _ => {}
        }
        rain.update();
        rain.render(&mut term, f < 10);
    }
    let lit = rain.level.iter().filter(|&&l| l > 0).count();
    let active = rain.drops.iter().filter(|d| d.active).count();
    println!("{} frames: {} lit cells, {} active drops, {} stream bytes", frames, lit, active, term.stream.len());
    let sizes: Vec<String> = term.frames.iter().map(|n| n.to_string()).collect();
    println!("bytes per frame: {}", join(&sizes, " "));
    let hash = term.stream.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
    println!("stream fnv1a {:08x}", hash);
    for line in &term.screen {
        println!("|{}|", line.iter().collect::<String>());
    }
}
fn join(v: &[String], sep: &str) -> String { let mut o = String::new(); for (i, s) in v.iter().enumerate() { if i > 0 { o.push_str(sep); } o.push_str(s); } o }
