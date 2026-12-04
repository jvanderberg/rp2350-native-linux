// stackfall.rs - a falling-block puzzle game for ANSI 256-colour terminals.
// A port of stackfall.c that compiles with rustc and with tinyrust; the OS
// calls (raw mode, poll, the clock, the window size) are in term.c.
//
// Build:  ./build.sh                                           (on the board)
//         cc -c term.c && rustc --edition 2021 -O main.rs -C link-arg=term.o
// Keys:   arrows or WASD / HJKL, z = rotate the other way, space = drop,
//         c = hold, p = pause, r = restart (when paused or over), q = quit.
// Test:   stackfall --demo N [SEED] [ansi]  plays N frames headless, with a
//         fixed seed, a simulated clock and a scripted player, and prints
//         the board as text (and with `ansi`, the last frame's escapes).

use std::fs;
use std::io::{self, Write};
use std::process;

extern "C" {
    fn term_begin() -> i32;
    fn term_end();
    fn term_now_us() -> i64;
    fn term_poll_ms(ms: i32) -> i32;
    fn term_read_byte() -> i32;
    fn term_size(cols: *mut i32, rows: *mut i32);
    fn term_quit_requested() -> i32;
    fn term_home(buf: *mut u8, cap: i32) -> i32;
}

const BW: usize = 10; // board width in cells
const BH: usize = 20; // board height in cells
const BOARD_COLS: i32 = ((BW as i32) + 2) * 2;
const PANEL_COLS: i32 = 27;
const SCREEN_COLS: i32 = BOARD_COLS + 3 + PANEL_COLS;
const SCREEN_ROWS: i32 = BH as i32 + 1;

const WALL_BG: u8 = 239;
const EMPTY_BG0: u8 = 233;
const EMPTY_BG1: u8 = 234;
const FLASH_BG: u8 = 255;

// Animated hard drop: the piece accelerates down, leaving a streak.
const DROP_FRAME_US: i64 = 16000;
const LAND_FLASH_US: i64 = 90000;

const KEY_QUEUE_CAP: usize = 8;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Key {
    None,
    Left,
    Right,
    Down,
    RotCw,
    RotCcw,
    Drop,
    Hold,
    Pause,
    Restart,
    Quit,
}

#[derive(Clone, Copy)]
struct Cell {
    x: i32,
    y: i32,
}

#[derive(Clone, Copy)]
struct Piece {
    kind: usize,
    rot: i32,
    x: i32,
    y: i32,
}

// Each shape: bounding-box size, its four blocks, and its colour.
struct Shape {
    size: i32,
    b: [(i32, i32); 4],
    color: u8,
}

static SHAPES: [Shape; 7] = [
    Shape { size: 4, b: [(0, 1), (1, 1), (2, 1), (3, 1)], color: 203 }, // long bar
    Shape { size: 2, b: [(0, 0), (1, 0), (0, 1), (1, 1)], color: 45 },  // square
    Shape { size: 3, b: [(1, 0), (0, 1), (1, 1), (2, 1)], color: 220 }, // tee
    Shape { size: 3, b: [(1, 0), (2, 0), (0, 1), (1, 1)], color: 170 }, // step R
    Shape { size: 3, b: [(0, 0), (1, 0), (1, 1), (2, 1)], color: 114 }, // step L
    Shape { size: 3, b: [(0, 0), (0, 1), (1, 1), (2, 1)], color: 208 }, // hook L
    Shape { size: 3, b: [(2, 0), (0, 1), (1, 1), (2, 1)], color: 69 },  // hook R
];

static KICKS: [(i32, i32); 6] = [(0, 0), (-1, 0), (1, 0), (-2, 0), (2, 0), (0, -1)];
static POINTS: [i64; 5] = [0, 100, 300, 500, 800];

type Grid = [[u8; BW]; BH];

// Piece geometry: the four cells of p, rotated clockwise p.rot times.
fn piece_cells(p: &Piece) -> [Cell; 4] {
    let s = &SHAPES[p.kind];
    let n = s.size;
    let mut out = [Cell { x: 0, y: 0 }; 4];
    for i in 0..4 {
        let (mut x, mut y) = s.b[i];
        for _ in 0..p.rot {
            let t = x;
            x = n - 1 - y;
            y = t;
        }
        out[i] = Cell { x: p.x + x, y: p.y + y };
    }
    out
}

fn fits_on(board: &Grid, p: &Piece) -> bool {
    for c in piece_cells(p).iter() {
        if c.x < 0 || c.x >= BW as i32 || c.y >= BH as i32 {
            return false;
        }
        if c.y >= 0 && board[c.y as usize][c.x as usize] != 0 {
            return false;
        }
    }
    true
}

// Where p comes to rest if it falls straight down.
fn drop_to_floor(board: &Grid, p: &Piece) -> Piece {
    let mut g = *p;
    loop {
        let mut t = g;
        t.y += 1;
        if !fits_on(board, &t) {
            return g;
        }
        g = t;
    }
}

fn put_num(out: &mut Vec<u8>, v: i64) {
    let mut v = v;
    if v < 0 {
        out.push(b'-');
        v = -v;
    }
    let mut tmp = [0u8; 20];
    let mut i = tmp.len();
    loop {
        i -= 1;
        tmp[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    out.extend_from_slice(&tmp[i..]);
}

// Where keys come from: the terminal, or the --demo script.
struct Input {
    demo: bool,
    bytes: Vec<u8>,
    pos: usize,
}

impl Input {
    fn byte(&mut self) -> i32 {
        if !self.demo {
            return unsafe { term_read_byte() };
        }
        if self.pos < self.bytes.len() {
            self.pos += 1;
            return self.bytes[self.pos - 1] as i32;
        }
        self.bytes.clear();
        self.pos = 0;
        -1
    }
}

struct Game {
    board: Grid, // 0 = empty, otherwise a colour
    cur: Piece,
    have_piece: bool,
    next_kind: usize,
    hold_kind: Option<usize>,
    hold_used: bool,
    score: i64,
    lines: i64,
    level: i64,
    best: i64,
    over: bool,
    paused: bool,
    quit: bool,
    next_fall: i64,
    clear_mask: u32, // rows flashing before removal
    clear_until: i64,
    dropping: bool,
    drop_speed: i32, // rows per frame, grows each frame
    drop_start_y: i32,
    drop_next: i64,
    landed: [Cell; 4], // last locked piece, flashed white
    landed_until: i64,
    // Keys pressed during a drop are replayed once the piece lands.
    key_queue: [Key; KEY_QUEUE_CAP],
    key_queue_len: usize,
    rng_state: u32,
    bag: [usize; 7],
    bag_left: usize,
    esc_state: i32,
    spawns: u32, // pieces spawned so far (the demo player watches it)
    ox: i32, // screen origin of the board
    oy: i32,
    hiscore_path: String,
    input: Input,
    out: Vec<u8>, // one frame of output, written with one write
}

impl Game {
    fn new(seed: u32, demo: bool) -> Game {
        Game {
            board: [[0u8; BW]; BH],
            cur: Piece { kind: 0, rot: 0, x: 0, y: 0 },
            have_piece: false,
            next_kind: 0,
            hold_kind: None,
            hold_used: false,
            score: 0,
            lines: 0,
            level: 1,
            best: 0,
            over: false,
            paused: false,
            quit: false,
            next_fall: 0,
            clear_mask: 0,
            clear_until: 0,
            dropping: false,
            drop_speed: 0,
            drop_start_y: 0,
            drop_next: 0,
            landed: [Cell { x: 0, y: 0 }; 4],
            landed_until: 0,
            key_queue: [Key::None; KEY_QUEUE_CAP],
            key_queue_len: 0,
            rng_state: seed,
            bag: [0; 7],
            bag_left: 0,
            esc_state: 0,
            spawns: 0,
            ox: 1,
            oy: 1,
            hiscore_path: String::new(),
            input: Input { demo: demo, bytes: Vec::new(), pos: 0 },
            out: Vec::new(),
        }
    }

    // ---- random numbers and the 7-piece bag ----

    fn rng(&mut self) -> u32 {
        self.rng_state ^= self.rng_state << 13;
        self.rng_state ^= self.rng_state >> 17;
        self.rng_state ^= self.rng_state << 5;
        self.rng_state
    }

    fn next_from_bag(&mut self) -> usize {
        if self.bag_left == 0 {
            for i in 0..7 {
                self.bag[i] = i;
            }
            for i in (1..7).rev() {
                let j = (self.rng() % (i as u32 + 1)) as usize;
                self.bag.swap(i, j);
            }
            self.bag_left = 7;
        }
        self.bag_left -= 1;
        self.bag[self.bag_left]
    }

    // ---- piece movement ----

    fn fits(&self, p: &Piece) -> bool {
        fits_on(&self.board, p)
    }

    fn try_move(&mut self, dx: i32, dy: i32) -> bool {
        let mut p = self.cur;
        p.x += dx;
        p.y += dy;
        if !self.fits(&p) {
            return false;
        }
        self.cur = p;
        true
    }

    fn try_rotate(&mut self, dir: i32) {
        let mut p = self.cur;
        p.rot = (p.rot + if dir > 0 { 1 } else { 3 }) & 3;
        for k in KICKS.iter() {
            let mut q = p;
            q.x += k.0;
            q.y += k.1;
            if self.fits(&q) {
                self.cur = q;
                return;
            }
        }
    }

    // ---- game flow ----

    fn fall_us(&self) -> i64 {
        let mut t: i64 = 800000;
        let mut i = 1;
        while i < self.level && t > 60000 {
            t = t * 85 / 100;
            i += 1;
        }
        if t < 60000 {
            60000
        } else {
            t
        }
    }

    fn load_best(&mut self) {
        let mut buf = [0u8; 200];
        let n = unsafe { term_home(buf.as_mut_ptr(), buf.len() as i32) };
        let n = if n < 0 { 0 } else { n as usize };
        let home = if n <= buf.len() {
            String::from_utf8_lossy(&buf[..n]).to_string()
        } else {
            String::from(".")
        };
        self.hiscore_path = format!("{}/.stackfall_best", home);
        if let Ok(text) = fs::read_to_string(&self.hiscore_path) {
            self.best = parse_leading_int(&text);
        }
    }

    fn save_best(&self) {
        if self.hiscore_path.is_empty() {
            return; // the demo never touches the file
        }
        let _ = fs::write(&self.hiscore_path, format!("{}\n", self.best));
    }

    fn game_over(&mut self) {
        self.over = true;
        self.have_piece = false;
        if self.score > self.best {
            self.best = self.score;
            self.save_best();
        }
    }

    fn spawn(&mut self, kind: usize, now: i64) {
        self.cur = Piece {
            kind: kind,
            rot: 0,
            x: (BW as i32 - SHAPES[kind].size) / 2,
            y: if kind == 0 { -1 } else { 0 }, // the bar sits on row 1 of its box
        };
        self.have_piece = true;
        self.spawns += 1;
        self.next_fall = now + self.fall_us();
        let cur = self.cur;
        if !self.fits(&cur) {
            self.game_over();
        }
    }

    fn spawn_next(&mut self, now: i64) {
        let k = self.next_kind;
        self.spawn(k, now);
        self.next_kind = self.next_from_bag();
    }

    fn lock_piece(&mut self, now: i64) {
        let c = piece_cells(&self.cur);
        let mut above = false;
        for i in 0..4 {
            if c[i].y < 0 {
                above = true;
            } else {
                self.board[c[i].y as usize][c[i].x as usize] = SHAPES[self.cur.kind].color;
            }
            self.landed[i] = c[i];
        }
        self.landed_until = now + LAND_FLASH_US;
        self.have_piece = false;
        self.hold_used = false;
        if above {
            self.game_over();
            return;
        }

        self.clear_mask = 0;
        for y in 0..BH {
            if self.board[y].iter().all(|&v| v != 0) {
                self.clear_mask |= 1u32 << y;
            }
        }
        if self.clear_mask != 0 {
            self.clear_until = now + 200000; // flash, then remove
        } else {
            self.spawn_next(now);
        }
    }

    fn finish_clear(&mut self, now: i64) {
        let mut n = 0;
        for y in 0..BH {
            if (self.clear_mask >> y) & 1 != 0 {
                let mut r = y;
                while r > 0 {
                    self.board[r] = self.board[r - 1];
                    r -= 1;
                }
                self.board[0] = [0u8; BW];
                n += 1;
            }
        }
        self.clear_mask = 0;
        self.score += POINTS[n] * self.level;
        self.lines += n as i64;
        self.level = 1 + self.lines / 10;
        self.spawn_next(now);
    }

    fn new_game(&mut self, now: i64) {
        self.board = [[0u8; BW]; BH];
        self.score = 0;
        self.lines = 0;
        self.level = 1;
        self.over = false;
        self.paused = false;
        self.clear_mask = 0;
        self.hold_kind = None;
        self.hold_used = false;
        self.bag_left = 0;
        self.dropping = false;
        self.landed_until = 0;
        self.key_queue_len = 0;
        self.next_kind = self.next_from_bag();
        self.spawn_next(now);
    }

    fn hard_drop(&mut self, now: i64) {
        let mut below = self.cur;
        below.y += 1;
        if !self.fits(&below) {
            // already resting: lock straight away
            self.lock_piece(now);
            return;
        }
        self.dropping = true;
        self.drop_speed = 1;
        self.drop_start_y = self.cur.y;
        self.drop_next = now;
    }

    // One frame of the drop animation. Returns true when the piece has landed.
    fn drop_step(&mut self, now: i64) -> bool {
        for _ in 0..self.drop_speed {
            if !self.try_move(0, 1) {
                break;
            }
            self.score += 2;
        }
        self.drop_speed += 1;
        self.drop_next = now + DROP_FRAME_US;

        let mut below = self.cur;
        below.y += 1;
        if self.fits(&below) {
            return false;
        }
        self.dropping = false;
        self.lock_piece(now);
        true
    }

    fn hold(&mut self, now: i64) {
        let t = self.cur.kind;
        if self.hold_used {
            return;
        }
        match self.hold_kind {
            None => {
                self.hold_kind = Some(t);
                self.spawn_next(now);
            }
            Some(h) => {
                self.hold_kind = Some(t);
                self.spawn(h, now);
            }
        }
        self.hold_used = true;
    }

    // ---- input ----

    fn read_key(&mut self) -> Key {
        loop {
            let c = self.input.byte();
            if c < 0 {
                return Key::None;
            }
            if self.esc_state == 1 {
                if c == '[' as i32 || c == 'O' as i32 {
                    self.esc_state = 2;
                    continue;
                }
                self.esc_state = 0;
            } else if self.esc_state == 2 {
                self.esc_state = 0;
                match c as u8 {
                    b'A' => return Key::RotCw,
                    b'B' => return Key::Down,
                    b'C' => return Key::Right,
                    b'D' => return Key::Left,
                    _ => continue,
                }
            }
            if c == 27 {
                self.esc_state = 1;
                continue;
            }
            let k = match c as u8 {
                b'a' | b'h' => Key::Left,
                b'd' | b'l' => Key::Right,
                b's' | b'j' => Key::Down,
                b'w' | b'k' | b'x' => Key::RotCw,
                b'z' => Key::RotCcw,
                b' ' => Key::Drop,
                b'c' => Key::Hold,
                b'p' => Key::Pause,
                b'r' => Key::Restart,
                b'q' | b'Q' | 3 => Key::Quit,
                _ => Key::None,
            };
            if k != Key::None {
                return k;
            }
        }
    }

    fn handle_key(&mut self, k: Key, now: i64) {
        if k == Key::Quit {
            self.quit = true;
            return;
        }
        if self.dropping || (self.clear_mask != 0 && !self.over) {
            if self.key_queue_len < KEY_QUEUE_CAP {
                self.key_queue[self.key_queue_len] = k;
                self.key_queue_len += 1;
            }
            return;
        }
        if k == Key::Restart && (self.over || self.paused) {
            self.new_game(now);
            return;
        }
        if self.over {
            return;
        }
        if k == Key::Pause {
            self.paused = !self.paused;
            if !self.paused {
                self.next_fall = now + self.fall_us();
            }
            return;
        }
        if self.paused || !self.have_piece {
            return;
        }

        match k {
            Key::Left => {
                self.try_move(-1, 0);
            }
            Key::Right => {
                self.try_move(1, 0);
            }
            Key::RotCw => self.try_rotate(1),
            Key::RotCcw => self.try_rotate(-1),
            Key::Drop => self.hard_drop(now),
            Key::Hold => self.hold(now),
            Key::Down => {
                if self.try_move(0, 1) {
                    self.score += 1;
                    self.next_fall = now + self.fall_us();
                } else {
                    self.lock_piece(now);
                }
            }
            _ => {}
        }
    }

    // ---- drawing ----

    fn put(&mut self, s: &str) {
        self.out.extend_from_slice(s.as_bytes());
    }

    fn blocks(&mut self, n: i32) {
        for _ in 0..n {
            self.put("  ");
        }
    }

    // Move the cursor (1-based row and column).
    fn goto(&mut self, row: i32, col: i32) {
        self.put("\x1b[");
        put_num(&mut self.out, row as i64);
        self.put(";");
        put_num(&mut self.out, col as i64);
        self.put("H");
    }

    fn bg(&mut self, color: u8) {
        self.put("\x1b[48;5;");
        put_num(&mut self.out, color as i64);
        self.put("m");
    }

    fn fg(&mut self, color: u8) {
        self.put("\x1b[38;5;");
        put_num(&mut self.out, color as i64);
        self.put("m");
    }

    fn reset(&mut self) {
        self.put("\x1b[0m");
    }

    // A small preview of a piece in a 4x2-cell box (8 columns).
    fn draw_mini(&mut self, row: i32, col: i32, kind: Option<usize>) {
        for r in 0..2 {
            self.goto(row + r, col);
            self.reset();
            self.put("        ");
        }
        let kind = match kind {
            Some(k) => k,
            None => return,
        };
        let s = &SHAPES[kind];
        for i in 0..4 {
            let (mut x, mut y) = s.b[i];
            if kind == 0 {
                y -= 1; // bar: use the top row
            } else if s.size == 2 {
                x += 1; // square: centre it
            }
            self.goto(row + y, col + x * 2);
            self.bg(s.color);
            self.blocks(1);
        }
        self.reset();
    }

    fn panel_line(&mut self, line: i32, text: &str) {
        let (row, col) = (self.oy + line, self.ox + BOARD_COLS + 3);
        self.goto(row, col);
        self.reset();
        self.put(text);
        self.put("\x1b[K");
    }

    fn panel_num(&mut self, line: i32, label: &str, v: i64) {
        let mut text = String::new();
        text.push_str(label);
        text.push_str("\x1b[1m");
        text.push_str(&v.to_string());
        self.panel_line(line, &text);
    }

    fn render(&mut self, now: i64) {
        let mut view: Grid = self.board;
        let mut ghost: Grid = [[0u8; BW]; BH];
        let mut trail: Grid = [[0u8; BW]; BH]; // 2 = just above piece, 1 = fainter
        let mut flash: Grid = [[0u8; BW]; BH];
        let color = SHAPES[self.cur.kind].color;

        if now < self.landed_until {
            for c in self.landed.iter() {
                if c.y >= 0 {
                    flash[c.y as usize][c.x as usize] = 1;
                }
            }
        }

        if self.have_piece && self.dropping {
            let fallen = self.cur.y - self.drop_start_y;
            for c in piece_cells(&self.cur).iter() {
                let mut d = 1;
                while d <= 2 && d <= fallen {
                    let ty = c.y - d;
                    if ty >= 0 && (trail[ty as usize][c.x as usize] as i32) < 3 - d {
                        trail[ty as usize][c.x as usize] = (3 - d) as u8;
                    }
                    d += 1;
                }
            }
        }

        if self.have_piece {
            let g = drop_to_floor(&self.board, &self.cur);
            for c in piece_cells(&g).iter() {
                if c.y >= 0 {
                    ghost[c.y as usize][c.x as usize] = color;
                }
            }
            for c in piece_cells(&self.cur).iter() {
                if c.y >= 0 {
                    view[c.y as usize][c.x as usize] = color;
                }
            }
        }

        // Board rows, with a wall on each side.
        for y in 0..BH {
            let (row, col) = (self.oy + y as i32, self.ox);
            self.goto(row, col);
            self.bg(WALL_BG);
            self.blocks(1);
            for x in 0..BW {
                let empty = if x & 1 != 0 { EMPTY_BG1 } else { EMPTY_BG0 };
                if (self.clear_mask >> y) & 1 != 0 {
                    self.bg(FLASH_BG);
                    self.blocks(1);
                } else if flash[y][x] != 0 {
                    self.bg(231);
                    self.blocks(1);
                } else if view[y][x] != 0 {
                    self.bg(view[y][x]);
                    self.blocks(1);
                } else if trail[y][x] != 0 {
                    self.bg(empty);
                    self.fg(color);
                    self.put(if trail[y][x] == 2 { "\u{2592}\u{2592}" } else { "\u{2591}\u{2591}" });
                } else if ghost[y][x] != 0 {
                    self.bg(empty);
                    self.fg(ghost[y][x]);
                    self.put("\u{2591}\u{2591}"); // light shade
                } else {
                    self.bg(empty);
                    self.blocks(1);
                }
            }
            self.bg(WALL_BG);
            self.blocks(1);
        }
        let (row, col) = (self.oy + BH as i32, self.ox);
        self.goto(row, col);
        self.bg(WALL_BG);
        self.blocks(BW as i32 + 2);
        self.reset();

        if self.paused || self.over {
            let msg = if self.over { "  GAME OVER  " } else { "   PAUSED    " };
            let (row, col) = (self.oy + BH as i32 / 2 - 1, self.ox + 2 + (BW as i32 * 2 - 13) / 2);
            self.goto(row, col);
            self.put("\x1b[1;97;48;5;52m");
            self.put(msg);
            self.reset();
        }

        // Side panel.
        self.panel_line(
            0,
            "\x1b[1;38;5;220mS\x1b[38;5;208mT\x1b[38;5;203mA\x1b[38;5;170mC\x1b[38;5;69mK\x1b[38;5;45mF\x1b[38;5;114mA\x1b[38;5;220mL\x1b[38;5;208mL\x1b[0m",
        );
        let (mrow, mcol) = (self.oy, self.ox + BOARD_COLS + 3);
        self.panel_line(2, "\x1b[38;5;245mNEXT\x1b[0m");
        let next = Some(self.next_kind);
        self.draw_mini(mrow + 3, mcol, next);
        self.panel_line(6, "\x1b[38;5;245mHOLD\x1b[0m");
        let held = self.hold_kind;
        self.draw_mini(mrow + 7, mcol, held);

        let (score, lines, level) = (self.score, self.lines, self.level);
        let best = if self.best > score { self.best } else { score };
        self.panel_num(10, "SCORE  ", score);
        self.panel_num(11, "LINES  ", lines);
        self.panel_num(12, "LEVEL  ", level);
        self.panel_num(13, "BEST   ", best);

        self.panel_line(15, "\x1b[38;5;245m\u{2190} \u{2192}  move    \u{2193}  soft drop");
        self.panel_line(16, "\x1b[38;5;245m\u{2191} x  rotate  z  rotate back");
        self.panel_line(17, "\x1b[38;5;245mspace drop    c  hold");
        self.panel_line(18, "\x1b[38;5;245mp  pause      q  quit");

        if self.over {
            self.panel_line(20, "\x1b[1;38;5;203mr to play again\x1b[0m");
        } else if self.paused {
            self.panel_line(20, "\x1b[38;5;220mr to restart\x1b[0m");
        } else {
            self.panel_line(20, "");
        }

        self.reset();
    }

    // ---- the main loop's parts ----

    // How long the main loop may sleep before the next timer is due (ms).
    fn timeout_ms(&self, now: i64) -> i32 {
        let mut timeout: i32 = 100;
        if !self.over && !self.paused {
            let mut due = if self.dropping {
                self.drop_next
            } else if self.clear_mask != 0 {
                self.clear_until
            } else {
                self.next_fall
            };
            if self.landed_until > now && self.landed_until < due {
                due = self.landed_until;
            }
            let ms = (due - now + 999) / 1000;
            if ms < timeout as i64 {
                timeout = if ms < 0 { 0 } else { ms as i32 };
            }
        }
        timeout
    }

    // Everything after the wait: keys, timers, the replayed key queue.
    // Returns true when the screen needs redrawing.
    fn tick(&mut self, now: i64) -> bool {
        let mut dirty = false;
        loop {
            let k = self.read_key();
            if k == Key::None {
                break;
            }
            self.handle_key(k, now);
            dirty = true;
        }

        if self.landed_until != 0 && now >= self.landed_until {
            self.landed_until = 0; // end of the landing flash
            dirty = true;
        }

        if !self.over && !self.paused {
            if self.dropping {
                if now >= self.drop_next {
                    dirty = true;
                    self.drop_step(now);
                }
            } else if self.clear_mask != 0 {
                if now >= self.clear_until {
                    self.finish_clear(now);
                    dirty = true;
                }
            } else if self.have_piece && now >= self.next_fall {
                if !self.try_move(0, 1) {
                    self.lock_piece(now);
                }
                self.next_fall = now + self.fall_us();
                dirty = true;
            }
        }

        // Replay keys pressed during a drop once the next piece is in.
        if self.key_queue_len > 0 && !self.dropping && self.clear_mask == 0 {
            let n = self.key_queue_len;
            self.key_queue_len = 0;
            for i in 0..n {
                let k = self.key_queue[i];
                self.handle_key(k, now);
            }
            dirty = true;
        }
        dirty
    }

    fn flush(&mut self) {
        let mut so = io::stdout();
        let _ = so.write_all(&self.out);
        let _ = so.flush();
        self.out.clear();
    }
}

// fscanf("%ld")'s reading: leading space, an optional sign, digits; 0 if none.
fn parse_leading_int(s: &str) -> i64 {
    let t = s.trim_start();
    let mut v: i64 = 0;
    let mut neg = false;
    let mut digits = 0;
    for (i, b) in t.bytes().enumerate() {
        if i == 0 && (b == b'-' || b == b'+') {
            neg = b == b'-';
            continue;
        }
        if b < b'0' || b > b'9' {
            break;
        }
        v = v.wrapping_mul(10).wrapping_add((b - b'0') as i64);
        digits += 1;
    }
    if digits == 0 {
        0
    } else if neg {
        -v
    } else {
        v
    }
}

// ---- the --demo player ----

// A scripted player for --demo: when a piece appears it picks the
// rotation and column that leave the best board, then walks the piece
// there one key a frame, spelling keys several ways so that every path
// through read_key is used. It also holds, soft-drops, pauses, presses
// keys during drops (the key queue) and restarts after a game over.
struct Player {
    lcg: u32,
    seen_spawns: u32,
    target_rot: i32,
    target_x: i32,
    actions: u32,
}

impl Player {
    fn rand(&mut self) -> u32 {
        self.lcg = self.lcg.wrapping_mul(1103515245).wrapping_add(12345);
        (self.lcg >> 16) & 0x7fff
    }

    fn plan(&mut self, g: &Game) {
        let mut best_score = i64::MIN;
        self.target_rot = g.cur.rot;
        self.target_x = g.cur.x;
        for rot in 0..4 {
            for x in -3..(BW as i32 + 1) {
                let p = Piece { kind: g.cur.kind, rot: rot, x: x, y: g.cur.y };
                if !fits_on(&g.board, &p) {
                    continue;
                }
                let s = evaluate(&g.board, &drop_to_floor(&g.board, &p));
                if s > best_score {
                    best_score = s;
                    self.target_rot = rot;
                    self.target_x = x;
                }
            }
        }
        self.actions = 0;
        if (g.spawns / 30) % 4 == 3 {
            // a careless stretch, so that games end and restart
            self.target_rot = (self.rand() % 4) as i32;
            self.target_x = (self.rand() % BW as u32) as i32 - 1;
        }
    }

    // The bytes this frame's keypresses send.
    fn frame(&mut self, g: &Game, frame: u32, out: &mut Vec<u8>) {
        if g.over {
            if frame % 40 == 0 {
                out.push(b'r');
            }
            return;
        }
        if frame % 500 == 250 || frame % 500 == 262 {
            out.push(b'p'); // pause, and resume 12 frames later
            return;
        }
        if g.paused {
            return;
        }
        if g.dropping {
            if self.rand() % 4 == 0 {
                out.push(b'x'); // queued, then replayed on the next piece
            }
            return;
        }
        if !g.have_piece || g.clear_mask != 0 {
            return;
        }
        if g.spawns != self.seen_spawns {
            self.seen_spawns = g.spawns;
            if g.spawns % 9 == 4 && !g.hold_used {
                out.push(b'c');
                return;
            }
            self.plan(g);
        }
        if frame % 2 == 1 {
            return; // one key every other frame
        }
        self.actions += 1;
        let r = self.rand();
        if self.actions > 12 {
            out.push(b' ');
        } else if g.cur.rot != self.target_rot {
            if (self.target_rot - g.cur.rot) & 3 == 3 {
                out.push(b'z');
            } else {
                match r % 4 {
                    0 => out.push(b'w'),
                    1 => out.push(b'k'),
                    2 => out.push(b'x'),
                    _ => out.extend_from_slice("\x1b[A".as_bytes()),
                }
            }
        } else if g.cur.x != self.target_x {
            let left = g.cur.x > self.target_x;
            match r % 4 {
                0 => out.push(if left { b'a' } else { b'd' }),
                1 => out.push(if left { b'h' } else { b'l' }),
                2 => out.extend_from_slice(if left { "\x1b[D".as_bytes() } else { "\x1b[C".as_bytes() }),
                _ => out.extend_from_slice(if left { "\x1bOD".as_bytes() } else { "\x1bOC".as_bytes() }),
            }
        } else if r % 5 == 0 {
            out.push(if r % 2 == 0 { b's' } else { b'j' }); // soft drop a row
        } else if r % 7 == 1 {
            out.extend_from_slice("\x1b[B".as_bytes());
        } else {
            out.push(b' ');
        }
        if r % 11 == 3 {
            out.extend_from_slice("\x1b[Z?".as_bytes()); // ignored bytes
        }
    }
}

// The player's view of a board after p locks: complete rows are good;
// holes, height and bumpiness are bad.
fn evaluate(board: &Grid, p: &Piece) -> i64 {
    let mut b = *board;
    for c in piece_cells(p).iter() {
        if c.y < 0 {
            return -1000000;
        }
        b[c.y as usize][c.x as usize] = 1;
    }
    let full = b.iter().filter(|row| row.iter().all(|&v| v != 0)).count() as i64;
    let mut heights = [0i64; BW];
    let mut holes = 0i64;
    for x in 0..BW {
        let mut seen = false;
        for y in 0..BH {
            if b[y][x] != 0 {
                if !seen {
                    heights[x] = (BH - y) as i64;
                    seen = true;
                }
            } else if seen {
                holes += 1;
            }
        }
    }
    let height: i64 = heights.iter().sum();
    let mut bump = 0i64;
    for x in 1..BW {
        bump += (heights[x] - heights[x - 1]).abs();
    }
    full * 760 - holes * 360 - height * 51 - bump * 18
}

fn fnv(h: u32, bytes: &[u8]) -> u32 {
    let mut h = h;
    for b in bytes.iter() {
        h = (h ^ *b as u32).wrapping_mul(16777619);
    }
    h
}

// The board as text: a letter per locked block (by colour), lower case
// for the falling piece, '.' for empty.
fn board_text(g: &Game) -> String {
    let letters = "IOTSZLJ".as_bytes();
    let mut s = String::new();
    let cells = piece_cells(&g.cur);
    for y in 0..BH {
        s.push('|');
        for x in 0..BW {
            let mut ch = '.';
            let v = g.board[y][x];
            if v != 0 {
                for k in 0..7 {
                    if SHAPES[k].color == v {
                        ch = letters[k] as char;
                    }
                }
            }
            if g.have_piece {
                for c in cells.iter() {
                    if c.x == x as i32 && c.y == y as i32 {
                        ch = (letters[g.cur.kind] + 32) as char;
                    }
                }
            }
            s.push(ch);
        }
        s.push_str("|\n");
    }
    s.push_str("+----------+\n");
    s
}

fn status_line(g: &Game, frame: u32, hash: u32) -> String {
    format!(
        "frame {} score {} lines {} level {} spawns {} over {} paused {} hold {:?} next {} hash {:08x}",
        frame, g.score, g.lines, g.level, g.spawns, g.over, g.paused, g.hold_kind, g.next_kind, hash
    )
}

fn demo(frames: u32, seed: u32, ansi: bool) {
    let mut g = Game::new(seed | 1, true);
    let mut p = Player { lcg: seed, seen_spawns: 0, target_rot: 0, target_x: 0, actions: 0 };
    g.ox = (80 - SCREEN_COLS) / 2 + 1;
    g.oy = (24 - SCREEN_ROWS) / 2 + 1;
    let mut now: i64 = 1000000;
    let mut hash: u32 = 2166136261;
    let mut dirty = true;
    g.new_game(now);
    let mut last = Vec::new();
    for frame in 0..frames {
        if dirty {
            g.render(now);
            hash = fnv(hash, &g.out);
            last = g.out.clone();
            g.out.clear();
        }
        // The real loop sleeps until a timer is due or a key comes; the
        // demo steps the clock by that timeout, capped at one 16 ms frame.
        let t = g.timeout_ms(now) as i64;
        now += if t < 16 { t * 1000 + 1000 } else { 16000 };
        let mut keys = Vec::new();
        p.frame(&g, frame, &mut keys);
        g.input.bytes = keys;
        g.input.pos = 0;
        dirty = g.tick(now);
        if frame % 100 == 99 {
            println!("{}", status_line(&g, frame + 1, hash));
        }
        if g.quit {
            break;
        }
    }
    println!("{}", status_line(&g, frames, hash));
    print!("{}", board_text(&g));
    if ansi {
        let mut so = io::stdout();
        let _ = so.flush();
        let _ = so.write_all(&last);
        let _ = so.write_all("\x1b[0m\n".as_bytes());
        let _ = so.flush();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1] == "--demo" {
        let frames = if args.len() > 2 { args[2].parse::<u32>().unwrap_or(1000) } else { 1000 };
        let seed = if args.len() > 3 { args[3].parse::<u32>().unwrap_or(1) } else { 1 };
        let ansi = args.len() > 4 && args[4] == "ansi";
        demo(frames, seed, ansi);
        return;
    }
    if args.len() > 1 {
        eprintln!("usage: stackfall [--demo FRAMES [SEED] [ansi]]");
        process::exit(2);
    }

    let mut cols: i32 = 0;
    let mut rows: i32 = 0;
    unsafe { term_size(&mut cols, &mut rows) };
    if cols < SCREEN_COLS || rows < SCREEN_ROWS {
        eprintln!(
            "stackfall needs a {}x{} terminal (this one is {}x{})",
            SCREEN_COLS, SCREEN_ROWS, cols, rows
        );
        process::exit(1);
    }

    let mut g = Game::new((unsafe { term_now_us() } as u32) | 1, false);
    g.ox = (cols - SCREEN_COLS) / 2 + 1;
    g.oy = (rows - SCREEN_ROWS) / 2 + 1;
    g.load_best();
    unsafe { term_begin() };
    g.new_game(unsafe { term_now_us() });

    let mut dirty = true;
    while !g.quit && unsafe { term_quit_requested() } == 0 {
        let now = unsafe { term_now_us() };
        if dirty {
            g.render(now);
            g.flush();
        }
        let timeout = g.timeout_ms(now);
        unsafe { term_poll_ms(timeout) };
        dirty = g.tick(unsafe { term_now_us() });
    }

    // print!'s buffer is empty here (frames go out through flush), and
    // term_end's escapes go straight to fd 1.
    g.flush();
    unsafe { term_end() };
    if g.score > g.best {
        g.best = g.score;
        g.save_best();
    }
    println!(
        "Stackfall: score {}, {} lines, level {} (best {})",
        g.score, g.lines, g.level, g.best
    );
}
