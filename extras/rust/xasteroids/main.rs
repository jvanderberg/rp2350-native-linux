//! xasteroids-rs - a vector rocks-in-space shooter in an X11 window, in
//! the Rust subset that tinyrust compiles on the board. The same game as
//! ../../games/xasteroids.c.
//!
//! Run:    ./xasteroids            on a glass console, or with DISPLAY set
//!         ./xasteroids -demo      the computer plays, over and over
//!         ./xasteroids -frames N  stop after N frames and print the
//!                                 time and bytes a frame took (for tests)
//! Keys:   left/right or a/d turn, up or w thrust, space or Ctrl fire,
//!         down, s or h hyperspace, p pause, q or Escape quit;
//!         space or Enter starts a game.
//!
//! Everything is drawn as thin line segments, in integer maths (the board
//! has no FPU). On the glass display the program draws in the window
//! itself, so nothing is cleared: each frame draws the last frame's
//! segments again in black, then the new ones, and touches only the pixels
//! that changed. Elsewhere (a back buffer, perhaps over a network) the
//! frame is cleared with one rectangle, and the text that stays put is
//! drawn once into a canvas and ORed in each frame. The text is drawn with
//! segments too, from a small stroke font.
//!
//! Positions are in 1/256 pixel. Sizes are given for a window 480 pixels
//! high and scaled to the window's smaller side. The game takes two steps
//! a frame: 40 a second, drawn 20 times a second.
//!
//! Modules: x11.rs (the X11 client, ../../lib/x11.h), os_linux.rs (the C
//! library on the board; os_macos.rs the same on a Mac, for rustc).

mod x11;

#[cfg(target_os = "linux")]
mod os_linux;
#[cfg(target_os = "linux")]
use os_linux as os;
#[cfg(target_os = "macos")]
mod os_macos;
#[cfg(target_os = "macos")]
use os_macos as os;

use x11::X;

const FRAME_MS: i64 = 50; // 20 frames a second: glass shows 20
const STEPS: i32 = 2; // game steps a frame
const Q: i32 = 256; // fixed point: 1/256 pixel
const MAX_ROCKS: usize = 48;
const ROCK_VERTS: usize = 10;
const MAX_SHOTS: usize = 4;
const MAX_USHOTS: usize = 2;
const MAX_PARTS: usize = 96;
const SHOT_LIFE: i32 = 18;
const USHOT_LIFE: i32 = 28;
const START_LIVES: i32 = 3;
const EXTRA_LIFE: i32 = 10000;
const TURN: i32 = 0x0a00; // a step's turn, in 65536ths of a turn

const TITLE: i32 = 0;
const PLAY: i32 = 1;
const OVER: i32 = 2;

// colour groups, drawn in this order
const G_ROCK: usize = 0;
const G_UFO: usize = 1;
const G_USHOT: usize = 2;
const G_FLAME: usize = 3;
const G_SPARK: usize = 4;
const G_WHITE: usize = 5;
const NGROUPS: usize = 6;
const GROUP_CAP: [usize; NGROUPS] = [1024, 128, 32, 32, 256, 512];

/// Ship outline, in half pixels at size 480, nose along +x.
const SHIP_PTS: [i32; 10] = [24, 0, -16, -15, -10, -12, -10, 12, -16, 15];
/// The ship's three lines, for its debris.
const SHIP_LINES: [[i32; 4]; 3] = [[24, 0, -16, -15], [24, 0, -16, 15], [-10, -12, -10, 12]];
const ROCK_R: [i32; 4] = [0, 9, 18, 36]; // pixels at 480
const ROCK_PTS: [i32; 4] = [0, 100, 50, 20];

#[derive(Clone, Copy)]
struct Rock {
    x: i32,
    y: i32,
    vx: i32,
    vy: i32,
    size: i32, // 3 big, 2 medium, 1 small; 0 gone
    rot: i32,
    spin: i32,
    f: [i32; ROCK_VERTS], // each vertex's radius, 256ths
}

#[derive(Clone, Copy)]
struct Shot {
    x: i32,
    y: i32,
    vx: i32,
    vy: i32,
    life: i32,
}

#[derive(Clone, Copy)]
struct Part {
    x: i32,
    y: i32,
    vx: i32,
    vy: i32,
    life: i32,
    group: usize,
}

#[derive(Clone, Copy)]
struct Debris {
    x: i32,
    y: i32,
    vx: i32,
    vy: i32,
    a: i32,
    spin: i32,
    l: [i32; 4],
}

struct Ship {
    x: i32,
    y: i32,
    vx: i32,
    vy: i32,
    a: i32,
    alive: bool,
    dead_for: i32, // steps since it blew up
    thrusting: bool,
    fire_wait: i32,
    invisible: i32,
}

struct Ufo {
    on: bool,
    small: bool,
    x: i32,
    y: i32,
    vx: i32,
    vy: i32,
    turn_in: i32,
    fire_in: i32,
}

/// What the ship is told to do this step, by the keys or the autopilot.
#[derive(Clone, Copy)]
struct Ctl {
    left: bool,
    right: bool,
    thrust: bool,
    fire: bool,
    fire_edge: bool,
    hyper_edge: bool,
}

const CTL_NONE: Ctl = Ctl { left: false, right: false, thrust: false, fire: false, fire_edge: false, hyper_edge: false };

struct Game {
    // the window
    w: i32,
    h: i32,
    wq: i32, // in 1/256 px
    hq: i32,
    s: i32, // scale: 256 for a window 480 high
    rng: u32,

    state: i32,
    demo: bool,
    paused: bool,
    score: i32,
    hiscore: i32,
    lives: i32,
    level: i32,
    next_extra: i32,
    rocks: Vec<Rock>,
    shots: Vec<Shot>,
    ushots: Vec<Shot>,
    parts: Vec<Part>,
    ship: Ship,
    debris: Vec<Debris>,
    ufo: Ufo,
    ufo_in: i32,   // steps until the next one
    level_in: i32, // steps until the next level starts, or 0
    over_for: i32, // steps since the game ended

    keys: Ctl, // held (and pressed since the last step, for the edges)
    taps: Ctl, // pressed since the last step: a short tap still counts
    ai: Ctl,

    // this frame's segments and the last's, by colour: segs[f * NGROUPS + g]
    segs: Vec<Vec<i16>>,
    cur: usize,
    group_px: [u32; NGROUPS],
    black: u32,

    // with a back buffer: the text that stays put, drawn into a canvas
    backbuf: bool,
    layer: u32,
    ovs: Vec<Vec<i16>>,
    ov_on: bool,
    ov_dirty: bool,
    ov_box: [i32; 4], // x0, y0, x1, y1 of what of the layer has lines
    ov_key: String,
}

fn wrap(v: i32, m: i32) -> i32 {
    let mut v = v;
    while v < 0 {
        v += m;
    }
    while v >= m {
        v -= m;
    }
    v
}

/// The shortest way from a to b on a wrapping axis m long.
fn wdelta(a: i32, b: i32, m: i32) -> i32 {
    let d = b - a;
    if d > m / 2 {
        d - m
    } else if d < -m / 2 {
        d + m
    } else {
        d
    }
}

/// v * (16.16 fraction), as i32
fn mulf(f: i32, v: i32) -> i32 {
    ((f as i64 * v as i64) >> 16) as i32
}

/// A glyph of the stroke font: on a grid 4 wide and 6 high, polylines of
/// "xy" digit pairs separated by spaces.
fn glyph(c: u8) -> &'static str {
    const DIGITS: [&str; 10] = [
        "0040460600",
        "2026",
        "004043030646",
        "00404606 0343",
        "000343 4046",
        "400003434606",
        "400006464303",
        "004046",
        "0040460600 0343",
        "4303004046",
    ];
    const LETTERS: [&str; 26] = [
        "0602204246 0444",
        "06003041423344453606 0333",
        "40000646",
        "00204244260600",
        "40000646 0333",
        "400006 0333",
        "41400006464323",
        "0006 4046 0343",
        "0040 2026 0646",
        "40462604",
        "0006 400346",
        "000646",
        "0600224046",
        "06004640",
        "0040460600",
        "0600404303",
        "004044260600 2446",
        "0600404303 1346",
        "400003434606",
        "0040 2026",
        "00064640",
        "002640",
        "0006244640",
        "0046 4006",
        "002240 2226",
        "00400646",
    ];
    let mut c = c;
    if c >= b'0' && c <= b'9' {
        return DIGITS[(c - b'0') as usize];
    }
    if c >= b'a' && c <= b'z' {
        c -= 32;
    }
    if c >= b'A' && c <= b'Z' {
        return LETTERS[(c - b'A') as usize];
    }
    match c {
        b'-' => "0343",
        b':' => "2122 2425",
        b'.' => "2526",
        b',' => "2527",
        b'/' => "4006",
        b'!' => "2023 2526",
        b'\'' => "2021",
        _ => "",
    }
}

fn text_width(s: &str, u: i32) -> i32 {
    s.len() as i32 * 6 * u - 2 * u
}

impl Game {
    fn new() -> Game {
        let mut segs: Vec<Vec<i16>> = Vec::new();
        let mut ovs: Vec<Vec<i16>> = Vec::new();
        let mut i = 0;
        while i < 2 * NGROUPS {
            segs.push(Vec::with_capacity(4 * GROUP_CAP[i % NGROUPS]));
            i += 1;
        }
        i = 0;
        while i < NGROUPS {
            ovs.push(Vec::with_capacity(4 * GROUP_CAP[i]));
            i += 1;
        }
        let rock = Rock { x: 0, y: 0, vx: 0, vy: 0, size: 0, rot: 0, spin: 0, f: [0; ROCK_VERTS] };
        let shot = Shot { x: 0, y: 0, vx: 0, vy: 0, life: 0 };
        let part = Part { x: 0, y: 0, vx: 0, vy: 0, life: 0, group: 0 };
        let deb = Debris { x: 0, y: 0, vx: 0, vy: 0, a: 0, spin: 0, l: [0; 4] };
        Game {
            w: 0,
            h: 0,
            wq: 0,
            hq: 0,
            s: 256,
            rng: 2463534242,
            state: TITLE,
            demo: false,
            paused: false,
            score: 0,
            hiscore: 0,
            lives: 0,
            level: 1,
            next_extra: EXTRA_LIFE,
            rocks: vec![rock; MAX_ROCKS],
            shots: vec![shot; MAX_SHOTS],
            ushots: vec![shot; MAX_USHOTS],
            parts: vec![part; MAX_PARTS],
            ship: Ship {
                x: 0,
                y: 0,
                vx: 0,
                vy: 0,
                a: 0xc000,
                alive: false,
                dead_for: 0,
                thrusting: false,
                fire_wait: 0,
                invisible: 0,
            },
            debris: vec![deb; 3],
            ufo: Ufo { on: false, small: false, x: 0, y: 0, vx: 0, vy: 0, turn_in: 0, fire_in: 0 },
            ufo_in: 0,
            level_in: 0,
            over_for: 0,
            keys: CTL_NONE,
            taps: CTL_NONE,
            ai: CTL_NONE,
            segs,
            cur: 0,
            group_px: [0; NGROUPS],
            black: 0,
            backbuf: false,
            layer: 0,
            ovs,
            ov_on: false,
            ov_dirty: false,
            ov_box: [0; 4],
            ov_key: String::new(),
        }
    }

    // ---- sizes and randomness ----

    /// a size at 480, in pixels
    fn sc(&self, v: i32) -> i32 {
        v * self.s / 256
    }

    /// a size at 480, in 1/256 px
    fn sq(&self, v: i32) -> i32 {
        v * self.s
    }

    fn rnd(&mut self) -> u32 {
        let mut r = self.rng;
        r ^= r << 13;
        r ^= r >> 17;
        r ^= r << 5;
        self.rng = r;
        r
    }

    fn rnd_in(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.rnd() % (hi - lo + 1) as u32) as i32
    }

    fn rnd_angle(&mut self) -> i32 {
        (self.rnd() & 0xffff) as i32
    }

    fn dist2(&self, ax: i32, ay: i32, bx: i32, by: i32) -> i64 {
        let dx = wdelta(ax, bx, self.wq) as i64;
        let dy = wdelta(ay, by, self.hq) as i64;
        dx * dx + dy * dy
    }

    /// Does the path from (px, py) moving by (vx, vy) pass within r of
    /// (cx, cy)? For shots, which move further in a step than a small
    /// target is wide.
    fn swept_hit(&self, px: i32, py: i32, vx: i32, vy: i32, cx: i32, cy: i32, r: i32) -> bool {
        let dx = wdelta(px, cx, self.wq) as i64;
        let dy = wdelta(py, cy, self.hq) as i64;
        let (vx, vy) = (vx as i64, vy as i64);
        let vv = vx * vx + vy * vy;
        let mut t = if vv == 0 { 0 } else { (dx * vx + dy * vy) * 256 / vv }; // along the path, 256ths
        if t < 0 {
            t = 0;
        }
        if t > 256 {
            t = 256;
        }
        let ex = dx - vx * t / 256;
        let ey = dy - vy * t / 256;
        ex * ex + ey * ey < r as i64 * r as i64
    }

    fn shot_hits(&self, s: &Shot, cx: i32, cy: i32, r: i32) -> bool {
        s.life > 0 && self.swept_hit(s.x - s.vx, s.y - s.vy, s.vx, s.vy, cx, cy, r)
    }

    fn mv(&self, x: i32, y: i32, vx: i32, vy: i32) -> (i32, i32) {
        (wrap(x + vx, self.wq), wrap(y + vy, self.hq))
    }

    // ---- segments ----

    fn seg(&mut self, g: usize, x1: i32, y1: i32, x2: i32, y2: i32) {
        let v = if self.ov_on {
            let b = &mut self.ov_box;
            let (lx, hx) = if x1 < x2 { (x1, x2) } else { (x2, x1) };
            let (ly, hy) = if y1 < y2 { (y1, y2) } else { (y2, y1) };
            if lx < b[0] {
                b[0] = lx;
            }
            if ly < b[1] {
                b[1] = ly;
            }
            if hx + 1 > b[2] {
                b[2] = hx + 1;
            }
            if hy + 1 > b[3] {
                b[3] = hy + 1;
            }
            &mut self.ovs[g]
        } else {
            &mut self.segs[self.cur * NGROUPS + g]
        };
        if v.len() >= 4 * GROUP_CAP[g] {
            return;
        }
        v.push(x1 as i16);
        v.push(y1 as i16);
        v.push(x2 as i16);
        v.push(y2 as i16);
    }

    /// Rotate (lx, ly), in units of `unit` 1/256 px, by angle a and add
    /// (x, y): a point of a shape, in pixels.
    fn rot_pt(x: i32, y: i32, a: i32, lx: i32, ly: i32, unit: i32) -> (i32, i32) {
        let c = x11::cos(a) as i64;
        let s = x11::sin(a) as i64;
        let (lx, ly, unit) = (lx as i64, ly as i64, unit as i64);
        let rx = ((lx * c - ly * s) * unit) >> 16;
        let ry = ((lx * s + ly * c) * unit) >> 16;
        (((x as i64 + rx) >> 8) as i32, ((y as i64 + ry) >> 8) as i32)
    }

    /// The copies of a shape of radius r (1/256 px) at (x, y) needed to
    /// show it wrapping round the edges: offsets in pixels, n of them.
    fn copies(&self, x: i32, y: i32, r: i32) -> ([i32; 4], [i32; 4], usize) {
        let mut xs = [0, 0];
        let mut ys = [0, 0];
        let mut nx = 1;
        let mut ny = 1;
        if x - r < 0 {
            xs[1] = self.w;
            nx = 2;
        } else if x + r >= self.wq {
            xs[1] = -self.w;
            nx = 2;
        }
        if y - r < 0 {
            ys[1] = self.h;
            ny = 2;
        } else if y + r >= self.hq {
            ys[1] = -self.h;
            ny = 2;
        }
        let mut ox = [0; 4];
        let mut oy = [0; 4];
        let mut n = 0;
        let mut i = 0;
        while i < nx {
            let mut j = 0;
            while j < ny {
                ox[n] = xs[i];
                oy[n] = ys[j];
                n += 1;
                j += 1;
            }
            i += 1;
        }
        (ox, oy, n)
    }

    /// A closed or open shape: pts in pixels, drawn at each wrapped copy.
    fn shape(&mut self, g: usize, pts: &[i32], closed: bool, x: i32, y: i32, r: i32) {
        let n = pts.len() / 2;
        let (ox, oy, k) = self.copies(x, y, r);
        let last = if closed { n } else { n - 1 };
        let mut c = 0;
        while c < k {
            let mut i = 0;
            while i < last {
                let j = (i + 1) % n;
                self.seg(g, pts[2 * i] + ox[c], pts[2 * i + 1] + oy[c], pts[2 * j] + ox[c], pts[2 * j + 1] + oy[c]);
                i += 1;
            }
            c += 1;
        }
    }

    /// Text with its top left at (x, y) pixels, u pixels to a grid step.
    fn text(&mut self, g: usize, x: i32, y: i32, u: i32, s: &str) {
        let mut x = x;
        for &ch in s.as_bytes() {
            let p = glyph(ch).as_bytes();
            let mut i = 0;
            while i < p.len() {
                let mut have = false;
                let mut px = 0;
                let mut py = 0;
                while i + 1 < p.len() && p[i] != b' ' {
                    let nx = x + (p[i] - b'0') as i32 * u;
                    let ny = y + (p[i + 1] - b'0') as i32 * u;
                    if have {
                        self.seg(g, px, py, nx, ny);
                    }
                    have = true;
                    px = nx;
                    py = ny;
                    i += 2;
                }
                while i < p.len() && p[i] == b' ' {
                    i += 1;
                }
            }
            x += 6 * u;
        }
    }

    fn text_center(&mut self, g: usize, y: i32, u: i32, s: &str) {
        let x = (self.w - text_width(s, u)) / 2;
        self.text(g, x, y, u, s);
    }

    // ---- the game ----

    fn add_score(&mut self, n: i32) {
        if self.state != PLAY {
            return;
        }
        self.score += n;
        if self.demo {
            return; // no extra ships or high score
        }
        if self.score >= self.next_extra {
            self.lives += 1;
            self.next_extra += EXTRA_LIFE;
        }
        if self.score > self.hiscore {
            self.hiscore = self.score;
        }
    }

    fn burst(&mut self, x: i32, y: i32, n: i32, speed: i32, g: usize) {
        let mut k = 0;
        let mut i = 0;
        while i < MAX_PARTS && k < n {
            if self.parts[i].life <= 0 {
                let a = self.rnd_angle();
                let sp = self.rnd_in(speed / 4, speed);
                let life = self.rnd_in(8, 20);
                self.parts[i] = Part { x, y, vx: mulf(x11::cos(a), sp), vy: mulf(x11::sin(a), sp), life, group: g };
                k += 1;
            }
            i += 1;
        }
    }

    fn new_rock(&mut self, size: i32, x: i32, y: i32) {
        let mut i = 0;
        while i < MAX_ROCKS {
            if self.rocks[i].size == 0 {
                let a = self.rnd_angle();
                let base = if size == 3 {
                    self.rnd_in(40, 70)
                } else if size == 2 {
                    self.rnd_in(60, 100)
                } else {
                    self.rnd_in(90, 140)
                };
                let mut sp = self.sq(base) / 64;
                sp += sp * (if self.level > 8 { 8 } else { self.level }) / 16;
                let rot = self.rnd_angle();
                let spin = self.rnd_in(-0x180, 0x180);
                let mut f = [0; ROCK_VERTS];
                let mut v = 0;
                while v < ROCK_VERTS {
                    f[v] = self.rnd_in(170, 255);
                    v += 1;
                }
                self.rocks[i] = Rock { x, y, vx: mulf(x11::cos(a), sp), vy: mulf(x11::sin(a), sp), size, rot, spin, f };
                return;
            }
            i += 1;
        }
    }

    fn rocks_left(&self) -> i32 {
        let mut n = 0;
        for r in &self.rocks {
            if r.size != 0 {
                n += 1;
            }
        }
        n
    }

    fn start_level(&mut self) {
        let mut n = 3 + self.level;
        if n > 11 {
            n = 11;
        }
        let far = self.sq(150) as i64;
        let mut i = 0;
        while i < n {
            // away from the middle, where the ship is
            loop {
                let x = (self.rnd() % self.wq as u32) as i32;
                let y = (self.rnd() % self.hq as u32) as i32;
                if self.dist2(x, y, self.wq / 2, self.hq / 2) >= far * far {
                    self.new_rock(3, x, y);
                    break;
                }
            }
            i += 1;
        }
        self.ufo_in = self.rnd_in(300, 500) - self.level * 20;
        if self.ufo_in < 160 {
            self.ufo_in = 160;
        }
    }

    fn place_ship(&mut self) {
        let sh = &mut self.ship;
        sh.x = self.wq / 2;
        sh.y = self.hq / 2;
        sh.vx = 0;
        sh.vy = 0;
        sh.a = 0xc000; // nose up
        sh.alive = true;
        sh.dead_for = 0;
        sh.invisible = 0;
    }

    fn new_game(&mut self) {
        let mut i = 0;
        while i < MAX_ROCKS {
            self.rocks[i].size = 0;
            i += 1;
        }
        i = 0;
        while i < MAX_SHOTS {
            self.shots[i].life = 0;
            i += 1;
        }
        i = 0;
        while i < MAX_USHOTS {
            self.ushots[i].life = 0;
            i += 1;
        }
        self.ufo.on = false;
        self.score = 0;
        self.lives = START_LIVES;
        self.level = 1;
        self.next_extra = EXTRA_LIFE;
        self.level_in = 0;
        self.state = PLAY;
        self.place_ship();
        self.start_level();
    }

    fn split_rock(&mut self, i: usize, by_player: bool) {
        let (size, x, y) = (self.rocks[i].size, self.rocks[i].x, self.rocks[i].y);
        if by_player {
            self.add_score(ROCK_PTS[size as usize]);
        }
        self.rocks[i].size = 0;
        let sp = self.sq(4);
        self.burst(x, y, 4 + 3 * size, sp, G_SPARK);
        if size > 1 {
            self.new_rock(size - 1, x, y);
            self.new_rock(size - 1, x, y);
        }
    }

    fn kill_ship(&mut self) {
        if !self.ship.alive {
            return;
        }
        self.ship.alive = false;
        self.ship.dead_for = 0;
        let (x, y, vx, vy, a) = (self.ship.x, self.ship.y, self.ship.vx, self.ship.vy, self.ship.a);
        let sp5 = self.sq(5);
        self.burst(x, y, 24, sp5, G_SPARK);
        let mut i = 0;
        while i < 3 {
            let da = self.rnd_angle();
            let r = self.rnd_in(30, 90);
            let sp = self.sq(r) / 64;
            let spin = self.rnd_in(-0x800, 0x800);
            self.debris[i] = Debris {
                x,
                y,
                vx: vx / 2 + mulf(x11::cos(da), sp),
                vy: vy / 2 + mulf(x11::sin(da), sp),
                a,
                spin,
                l: SHIP_LINES[i],
            };
            i += 1;
        }
        if !self.demo {
            self.lives -= 1;
        }
    }

    fn kill_ufo(&mut self, by_player: bool) {
        if by_player {
            let pts = if self.ufo.small { 1000 } else { 200 };
            self.add_score(pts);
        }
        let sp = self.sq(5);
        let (x, y) = (self.ufo.x, self.ufo.y);
        self.burst(x, y, 20, sp, G_UFO);
        self.ufo.on = false;
        self.ufo_in = self.rnd_in(250, 450);
    }

    /// The computer's play, for -demo and the title screen.
    fn autopilot(&mut self) {
        self.ai = CTL_NONE;
        if !self.ship.alive {
            return;
        }
        let (sx, sy, sa) = (self.ship.x, self.ship.y, self.ship.a);
        let mut best: i64 = -1;
        let mut tx = 0;
        let mut ty = 0;
        let mut tr = 0;
        for r in &self.rocks {
            if r.size == 0 {
                continue;
            }
            let dd = self.dist2(sx, sy, r.x, r.y);
            if best < 0 || dd < best {
                best = dd;
                tx = r.x + r.vx * 8;
                ty = r.y + r.vy * 8;
                tr = self.sq(ROCK_R[r.size as usize]);
            }
        }
        if self.ufo.on {
            tx = self.ufo.x;
            ty = self.ufo.y;
            tr = self.sq(10);
            best = 0;
        }
        if best < 0 {
            return;
        }
        let hx = x11::cos(sa) as i64;
        let hy = x11::sin(sa) as i64;
        let dx = wdelta(sx, tx, self.wq) as i64;
        let dy = wdelta(sy, ty, self.hq) as i64;
        let d = dx * dx + dy * dy;
        // sin and cos of the angle to it, against the heading, scaled
        let cross = (hx * dy - hy * dx) >> 16;
        let dot = (hx * dx + hy * dy) >> 16;
        // turn unless it's about dead ahead (a step's turn is 14 degrees)
        if dot < 0 || cross * cross * 32 > dot * dot {
            if cross > 0 {
                self.ai.right = true;
            } else {
                self.ai.left = true;
            }
        }
        if dot > 0 && cross * cross * 64 < dot * dot {
            self.ai.fire = true;
            self.ai.fire_edge = self.rnd() & 3 == 0;
        }
        let far = self.sq(220) as i64;
        if d > far * far && self.rnd() & 3 == 0 {
            self.ai.thrust = true;
        }
        let near = (tr + self.sq(14)) as i64;
        if d < near * near && self.rnd() & 7 == 0 {
            self.ai.hyper_edge = true;
        }
    }

    /// One step of the game.
    fn step(&mut self) {
        if self.paused {
            return;
        }
        let input;
        if self.demo || self.state != PLAY {
            self.autopilot();
            input = self.ai;
        } else {
            input = Ctl {
                left: self.keys.left || self.taps.left,
                right: self.keys.right || self.taps.right,
                thrust: self.keys.thrust || self.taps.thrust,
                fire: self.keys.fire,
                fire_edge: self.taps.fire_edge,
                hyper_edge: self.taps.hyper_edge,
            };
        }
        self.taps = CTL_NONE;
        if self.state == TITLE && !self.ship.alive && self.ship.dead_for > 60 {
            self.place_ship();
        }

        // the ship
        if self.ship.alive {
            let thrust = self.sq(26) / 64; // a step's push
            if input.left {
                self.ship.a -= TURN;
            }
            if input.right {
                self.ship.a += TURN;
            }
            self.ship.a &= 0xffff;
            self.ship.thrusting = input.thrust;
            let a = self.ship.a;
            if input.thrust {
                self.ship.vx += mulf(x11::cos(a), thrust);
                self.ship.vy += mulf(x11::sin(a), thrust);
            }
            self.ship.vx -= self.ship.vx / 48;
            self.ship.vy -= self.ship.vy / 48;
            let v2 = self.ship.vx as i64 * self.ship.vx as i64 + self.ship.vy as i64 * self.ship.vy as i64;
            let most = self.sq(11) as i64;
            if v2 > most * most {
                self.ship.vx = self.ship.vx * 15 / 16;
                self.ship.vy = self.ship.vy * 15 / 16;
            }
            let (nx, ny) = self.mv(self.ship.x, self.ship.y, self.ship.vx, self.ship.vy);
            self.ship.x = nx;
            self.ship.y = ny;
            if self.ship.fire_wait > 0 {
                self.ship.fire_wait -= 1;
            }
            if (input.fire_edge || (input.fire && self.ship.fire_wait == 0)) && self.state != OVER {
                let mut i = 0;
                while i < MAX_SHOTS {
                    if self.shots[i].life <= 0 {
                        let sp = self.sq(14);
                        let nose = self.sq(12);
                        let (c, s) = (x11::cos(a), x11::sin(a));
                        self.shots[i] = Shot {
                            x: wrap(self.ship.x + mulf(c, nose), self.wq),
                            y: wrap(self.ship.y + mulf(s, nose), self.hq),
                            vx: self.ship.vx + mulf(c, sp),
                            vy: self.ship.vy + mulf(s, sp),
                            life: SHOT_LIFE,
                        };
                        self.ship.fire_wait = 5;
                        break;
                    }
                    i += 1;
                }
            }
            if input.hyper_edge {
                self.ship.x = (self.rnd() % self.wq as u32) as i32;
                self.ship.y = (self.rnd() % self.hq as u32) as i32;
                self.ship.vx = 0;
                self.ship.vy = 0;
                self.ship.invisible = 6;
            }
            if self.ship.invisible > 0 {
                self.ship.invisible -= 1;
            }
        } else {
            self.ship.dead_for += 1;
            let mut i = 0;
            while i < 3 {
                let d = self.debris[i];
                let (nx, ny) = self.mv(d.x, d.y, d.vx, d.vy);
                self.debris[i].x = nx;
                self.debris[i].y = ny;
                self.debris[i].a = (d.a + d.spin) & 0xffff;
                i += 1;
            }
            // back when the middle is clear
            if self.state == PLAY && self.lives > 0 && self.ship.dead_for > 50 {
                let mut clear = true;
                let (cx, cy) = (self.wq / 2, self.hq / 2);
                for r in &self.rocks {
                    if r.size != 0 {
                        let m = self.sq(ROCK_R[r.size as usize] + 70) as i64;
                        if self.dist2(r.x, r.y, cx, cy) < m * m {
                            clear = false;
                        }
                    }
                }
                let m = self.sq(120) as i64;
                if self.ufo.on && self.dist2(self.ufo.x, self.ufo.y, cx, cy) < m * m {
                    clear = false;
                }
                if clear || self.ship.dead_for > 200 {
                    self.place_ship();
                }
            }
            if self.state == PLAY && self.lives <= 0 && self.ship.dead_for > 40 {
                self.state = OVER;
                self.over_for = 0;
            }
        }

        // shots, rocks
        let mut i = 0;
        while i < MAX_SHOTS {
            let s = self.shots[i];
            if s.life > 0 {
                let (nx, ny) = self.mv(s.x, s.y, s.vx, s.vy);
                self.shots[i] = Shot { x: nx, y: ny, vx: s.vx, vy: s.vy, life: s.life - 1 };
            }
            i += 1;
        }
        i = 0;
        while i < MAX_USHOTS {
            let s = self.ushots[i];
            if s.life > 0 {
                let (nx, ny) = self.mv(s.x, s.y, s.vx, s.vy);
                self.ushots[i] = Shot { x: nx, y: ny, vx: s.vx, vy: s.vy, life: s.life - 1 };
            }
            i += 1;
        }
        i = 0;
        while i < MAX_ROCKS {
            let r = self.rocks[i];
            if r.size != 0 {
                let (nx, ny) = self.mv(r.x, r.y, r.vx, r.vy);
                self.rocks[i].x = nx;
                self.rocks[i].y = ny;
                self.rocks[i].rot = (r.rot + r.spin) & 0xffff;
            }
            i += 1;
        }

        // the saucer
        if !self.ufo.on && self.state != OVER && self.ship.alive {
            self.ufo_in -= 1;
            if self.ufo_in <= 0 {
                let from_left = self.rnd() & 1 != 0;
                let small = if self.score >= 10000 { self.rnd() % 4 != 0 } else { self.rnd() % 4 == 0 };
                let y = (self.rnd() % self.hq as u32) as i32;
                let speed = self.sq(if small { 5 } else { 3 }) / 2;
                self.ufo = Ufo {
                    on: true,
                    small,
                    x: if from_left { 0 } else { self.wq - 1 },
                    y,
                    vx: if from_left { speed } else { -speed },
                    vy: 0,
                    turn_in: 20,
                    fire_in: 20,
                };
            }
        }
        if self.ufo.on {
            self.ufo.x += self.ufo.vx;
            self.ufo.y = wrap(self.ufo.y + self.ufo.vy, self.hq);
            if self.ufo.x < 0 || self.ufo.x >= self.wq {
                self.ufo.on = false;
                self.ufo_in = self.rnd_in(200, 400);
            }
            self.ufo.turn_in -= 1;
            if self.ufo.turn_in <= 0 {
                let speed = if self.ufo.vx < 0 { -self.ufo.vx } else { self.ufo.vx };
                self.ufo.vy = self.rnd_in(-1, 1) * speed;
                self.ufo.turn_in = self.rnd_in(15, 40);
            }
            self.ufo.fire_in -= 1;
            if self.ufo.fire_in <= 0 && self.ufo.on {
                self.ufo.fire_in = if self.ufo.small { 14 } else { 22 };
                self.ufo_fire();
            }
        }

        // particles
        i = 0;
        while i < MAX_PARTS {
            let p = self.parts[i];
            if p.life > 0 {
                let (nx, ny) = self.mv(p.x, p.y, p.vx, p.vy);
                self.parts[i].x = nx;
                self.parts[i].y = ny;
                self.parts[i].life = p.life - 1;
            }
            i += 1;
        }

        self.collide();

        // the next level
        if self.rocks_left() == 0 && self.state != OVER {
            if self.level_in == 0 {
                self.level_in = 40;
            } else {
                self.level_in -= 1;
                if self.level_in == 0 {
                    self.level += 1;
                    self.start_level();
                }
            }
        }
        if self.state == OVER {
            self.over_for += 1;
            if self.demo && self.over_for > 60 {
                self.new_game();
            }
        }
    }

    fn ufo_fire(&mut self) {
        let mut i = 0;
        while i < MAX_USHOTS {
            if self.ushots[i].life <= 0 {
                let mut a = self.rnd_angle();
                if self.ufo.small && self.ship.alive {
                    // aimed, roughly: the step round nearest the ship, then off by err
                    let dx = wdelta(self.ufo.x, self.ship.x, self.wq) as i64;
                    let dy = wdelta(self.ufo.y, self.ship.y, self.hq) as i64;
                    let mut bestd: i64 = 0;
                    let mut have = false;
                    let mut t = 0;
                    while t < 0x10000 {
                        let dd = x11::cos(t) as i64 * dx + x11::sin(t) as i64 * dy;
                        if !have || dd > bestd {
                            bestd = dd;
                            a = t;
                            have = true;
                        }
                        t += 0x400;
                    }
                    let mut err = 0x1800 - (self.score / 1000) * 0x100;
                    if err < 0x200 {
                        err = 0x200;
                    }
                    a += self.rnd_in(-err, err);
                }
                let sp = self.sq(9);
                self.ushots[i] = Shot {
                    x: self.ufo.x,
                    y: self.ufo.y,
                    vx: mulf(x11::cos(a), sp),
                    vy: mulf(x11::sin(a), sp),
                    life: USHOT_LIFE,
                };
                return;
            }
            i += 1;
        }
    }

    /// Hits: shots and rocks, the ship, the saucer.
    fn collide(&mut self) {
        let ship_r = self.sq(8);
        let mut i = 0;
        while i < MAX_ROCKS {
            let r = self.rocks[i];
            if r.size == 0 {
                i += 1;
                continue;
            }
            let rr = self.sq(ROCK_R[r.size as usize]) * 7 / 8;
            let mut hit = 0; // 1 by the player, 2 otherwise
            let mut j = 0;
            while j < MAX_SHOTS && hit == 0 {
                if self.shot_hits(&self.shots[j], r.x, r.y, rr) {
                    self.shots[j].life = 0;
                    hit = 1;
                }
                j += 1;
            }
            j = 0;
            while j < MAX_USHOTS && hit == 0 {
                if self.shot_hits(&self.ushots[j], r.x, r.y, rr) {
                    self.ushots[j].life = 0;
                    hit = 2;
                }
                j += 1;
            }
            let near = (rr + ship_r) as i64;
            let hit_ship =
                hit == 0 && self.ship.alive && self.ship.invisible == 0 && self.dist2(r.x, r.y, self.ship.x, self.ship.y) < near * near;
            let ur = rr + self.sq(if self.ufo.small { 5 } else { 10 });
            let hit_ufo = hit == 0 && !hit_ship && self.ufo.on && self.dist2(r.x, r.y, self.ufo.x, self.ufo.y) < ur as i64 * ur as i64;
            if hit != 0 {
                self.split_rock(i, hit == 1);
            } else if hit_ship {
                self.split_rock(i, true);
                self.kill_ship();
            } else if hit_ufo {
                self.split_rock(i, false);
                self.kill_ufo(false);
            }
            i += 1;
        }
        if self.ufo.on {
            let ur = self.sq(if self.ufo.small { 6 } else { 11 });
            let mut j = 0;
            while j < MAX_SHOTS && self.ufo.on {
                if self.shot_hits(&self.shots[j], self.ufo.x, self.ufo.y, ur) {
                    self.shots[j].life = 0;
                    self.kill_ufo(true);
                }
                j += 1;
            }
            let near = (ur + ship_r) as i64;
            if self.ufo.on
                && self.ship.alive
                && self.ship.invisible == 0
                && self.dist2(self.ufo.x, self.ufo.y, self.ship.x, self.ship.y) < near * near
            {
                self.kill_ufo(true);
                self.kill_ship();
            }
        }
        if self.ship.alive && self.ship.invisible == 0 {
            let mut j = 0;
            while j < MAX_USHOTS {
                if self.shot_hits(&self.ushots[j], self.ship.x, self.ship.y, ship_r) {
                    self.ushots[j].life = 0;
                    self.kill_ship();
                }
                j += 1;
            }
        }
    }

    // ---- drawing ----

    fn draw_ship_at(&mut self, g: usize, x: i32, y: i32, a: i32, unit: i32) {
        let mut p = [0i32; 10];
        let mut i = 0;
        while i < 5 {
            let (px, py) = Game::rot_pt(x, y, a, SHIP_PTS[2 * i], SHIP_PTS[2 * i + 1], unit);
            p[2 * i] = px;
            p[2 * i + 1] = py;
            i += 1;
        }
        // the nose to each wing tip, and the back between them
        let r = self.sq(13);
        let (ox, oy, k) = self.copies(x, y, r);
        let mut c = 0;
        while c < k {
            let (dx, dy) = (ox[c], oy[c]);
            self.seg(g, p[0] + dx, p[1] + dy, p[2] + dx, p[3] + dy);
            self.seg(g, p[0] + dx, p[1] + dy, p[8] + dx, p[9] + dy);
            self.seg(g, p[4] + dx, p[5] + dy, p[6] + dx, p[7] + dy);
            c += 1;
        }
    }

    fn draw_rock(&mut self, i: usize) {
        let r = self.rocks[i];
        let rad = self.sq(ROCK_R[r.size as usize]);
        let mut p = [0i32; 2 * ROCK_VERTS];
        let mut v = 0;
        while v < ROCK_VERTS {
            let a = r.rot + v as i32 * (0x10000 / ROCK_VERTS as i32);
            let (px, py) = Game::rot_pt(r.x, r.y, a, r.f[v], 0, rad / 256);
            p[2 * v] = px;
            p[2 * v + 1] = py;
            v += 1;
        }
        self.shape(G_ROCK, &p, true, r.x, r.y, rad);
    }

    fn draw_ufo(&mut self) {
        // in pixels at 480 for the big one: hull, band, dome
        const PTS: [[i32; 4]; 10] = [
            [-12, 1, 12, 1],
            [-12, 1, -5, -3],
            [12, 1, 5, -3],
            [-5, -3, 5, -3],
            [-12, 1, -5, 5],
            [12, 1, 5, 5],
            [-5, 5, 5, 5],
            [-5, -3, -3, -7],
            [5, -3, 3, -7],
            [-3, -7, 3, -7],
        ];
        let u = if self.ufo.small { self.s / 2 } else { self.s };
        let (x, y) = (self.ufo.x, self.ufo.y);
        let r = self.sq(13);
        let (ox, oy, k) = self.copies(x, y, r);
        let mut c = 0;
        while c < k {
            for l in &PTS {
                self.seg(
                    G_UFO,
                    ((x + l[0] * u) >> 8) + ox[c],
                    ((y + l[1] * u) >> 8) + oy[c],
                    ((x + l[2] * u) >> 8) + ox[c],
                    ((y + l[3] * u) >> 8) + oy[c],
                );
            }
            c += 1;
        }
    }

    fn draw_shot(&mut self, g: usize, s: Shot) {
        let (x, y) = (s.x >> 8, s.y >> 8);
        // a short streak behind it
        self.seg(g, x, y, x - s.vx / 512, y - s.vy / 512);
        self.seg(g, x + 1, y, x + 1, y + 1);
    }

    fn unit(&self) -> i32 {
        let u = self.sc(3);
        if u > 1 {
            u
        } else {
            1
        }
    }

    fn draw_hud(&mut self) {
        let u = self.unit();
        let m = self.sc(14);
        if self.state != TITLE {
            let s = self.score.to_string();
            self.text(G_WHITE, m, m, u, &s);
        }
        if self.hiscore > 0 {
            let s = self.hiscore.to_string();
            self.text_center(G_WHITE, m, if u > 1 { u - 1 } else { 1 }, &s);
        }
        if self.state == PLAY {
            let mut i = 0;
            while i < self.lives && i < 10 {
                let x = self.sq(20 + 18 * i) + m * Q;
                let y = self.sq(10) + m * Q + 7 * u * Q;
                let unit = self.s / 3;
                self.draw_ship_at(G_WHITE, x, y, 0xc000, unit);
                i += 1;
            }
        }
    }

    /// This frame's segments.
    fn draw(&mut self) {
        let u = self.unit();
        let mut g = 0;
        while g < NGROUPS {
            self.segs[self.cur * NGROUPS + g].clear();
            g += 1;
        }
        let mut i = 0;
        while i < MAX_ROCKS {
            if self.rocks[i].size != 0 {
                self.draw_rock(i);
            }
            i += 1;
        }
        if self.ufo.on {
            self.draw_ufo();
        }
        i = 0;
        while i < MAX_USHOTS {
            let s = self.ushots[i];
            if s.life > 0 {
                self.draw_shot(G_USHOT, s);
            }
            i += 1;
        }
        i = 0;
        while i < MAX_SHOTS {
            let s = self.shots[i];
            if s.life > 0 {
                self.draw_shot(G_WHITE, s);
            }
            i += 1;
        }
        i = 0;
        while i < MAX_PARTS {
            let p = self.parts[i];
            if p.life > 0 {
                self.seg(p.group, p.x >> 8, p.y >> 8, (p.x >> 8) + 1, p.y >> 8);
            }
            i += 1;
        }
        let half = self.s / 2;
        if self.ship.alive && self.ship.invisible == 0 && self.state != OVER {
            let (x, y, a) = (self.ship.x, self.ship.y, self.ship.a);
            self.draw_ship_at(G_WHITE, x, y, a, half);
            if self.ship.thrusting && self.rnd() & 1 != 0 {
                let len = -18 - (self.rnd() % 6) as i32;
                let (x0, y0) = Game::rot_pt(x, y, a, -10, -6, half);
                let (x1, y1) = Game::rot_pt(x, y, a, len, 0, half);
                let (x2, y2) = Game::rot_pt(x, y, a, -10, 6, half);
                let r = self.sq(14);
                self.shape(G_FLAME, &[x0, y0, x1, y1, x2, y2], false, x, y, r);
            }
        } else if !self.ship.alive && self.ship.dead_for < 40 {
            let mut i = 0;
            while i < 3 {
                let d = self.debris[i];
                let (x1, y1) = Game::rot_pt(d.x, d.y, d.a, d.l[0], d.l[1], half);
                let (x2, y2) = Game::rot_pt(d.x, d.y, d.a, d.l[2], d.l[3], half);
                self.seg(G_WHITE, x1, y1, x2, y2);
                i += 1;
            }
        }

        self.draw_hud();

        // the text that stays put: into the layer, when it has changed
        if self.backbuf {
            let key = format!(
                "{} {} {} {} {} {} {}x{}",
                self.state,
                self.over_for > 20 && !self.demo,
                self.paused,
                if self.level_in > 0 && self.level_in < 30 { self.level + 1 } else { 0 },
                self.demo && self.state == PLAY,
                self.hiscore,
                self.w,
                self.h
            );
            if key == self.ov_key {
                return;
            }
            self.ov_key = key;
            let mut g = 0;
            while g < NGROUPS {
                self.ovs[g].clear();
                g += 1;
            }
            self.ov_box = [0x7fff, 0x7fff, 0, 0];
            self.ov_on = true;
            self.ov_dirty = true;
        }
        let small = if u > 1 { u - 1 } else { 1 };
        if self.state == TITLE {
            let (h3, hb) = (self.h / 3, self.h - 14 * u);
            self.text_center(G_WHITE, h3, u * 2, "XASTEROIDS");
            self.text_center(G_WHITE, h3 + 18 * u, u, "PRESS SPACE TO START");
            self.text_center(G_ROCK, hb, small, "ARROWS TURN, THRUST  SPACE FIRE  DOWN HYPERSPACE");
        } else if self.state == OVER {
            let h2 = self.h / 2;
            self.text_center(G_WHITE, h2 - 6 * u, u * 2, "GAME OVER");
            if self.over_for > 20 && !self.demo {
                self.text_center(G_WHITE, h2 + 12 * u, u, "PRESS SPACE TO PLAY AGAIN");
            }
        } else if self.paused {
            let h2 = self.h / 2;
            self.text_center(G_WHITE, h2 - 3 * u, u * 2, "PAUSED");
        } else if self.level_in > 0 && self.level_in < 30 {
            let s = format!("LEVEL {}", self.level + 1);
            let h2 = self.h / 2;
            self.text_center(G_WHITE, h2 - 3 * u, u * 2, &s);
        }
        if self.demo && self.state == PLAY {
            let hb = self.h - 10 * u;
            self.text_center(G_ROCK, hb, small, "DEMO");
        }
        self.ov_on = false;
    }

    fn draw_groups(&self, x: &mut X, overlay: bool) {
        let mut g = 0;
        while g < NGROUPS {
            let v = if overlay { &self.ovs[g] } else { &self.segs[self.cur * NGROUPS + g] };
            if v.len() > 0 {
                x.color(self.group_px[g]);
                x.segments(v);
            }
            g += 1;
        }
    }

    /// Erase the last frame, draw this one.
    fn show(&mut self, x: &mut X) {
        let last = 1 - self.cur;
        x.color(self.black);
        if self.backbuf {
            x.fill_rect(0, 0, self.w, self.h);
            if self.ov_dirty {
                x.target(self.layer);
                x.fill_rect(0, 0, self.w, self.h);
                self.draw_groups(x, true);
                x.target(0);
                self.ov_dirty = false;
            }
            self.draw_groups(x, false);
            let b = self.ov_box;
            if b[2] > b[0] {
                x.function(x11::GX_OR); // black in the layer leaves what's under it
                x.blit(self.layer, b[0], b[1], b[2] - b[0], b[3] - b[1], b[0], b[1]);
                x.function(x11::GX_COPY);
            }
        } else {
            // the last frame's segments again, in black
            let mut g = 0;
            while g < NGROUPS {
                x.segments(&self.segs[last * NGROUPS + g]);
                g += 1;
            }
            self.draw_groups(x, false);
        }
        x.present();
        self.cur = last;
    }

    fn layout(&mut self, x: &mut X) {
        let (old_wq, old_hq) = (self.wq, self.hq);
        self.w = x.width;
        self.h = x.height;
        let m = if self.w < self.h { self.w } else { self.h };
        self.s = m * 256 / 480;
        if self.s < 64 {
            self.s = 64;
        }
        self.wq = self.w * Q;
        self.hq = self.h * Q;
        if old_wq != 0 && (old_wq != self.wq || old_hq != self.hq) {
            // keep everything where it was, as a part of the window
            let mut i = 0;
            while i < MAX_ROCKS {
                self.rocks[i].x = (self.rocks[i].x as i64 * self.wq as i64 / old_wq as i64) as i32;
                self.rocks[i].y = (self.rocks[i].y as i64 * self.hq as i64 / old_hq as i64) as i32;
                i += 1;
            }
            self.ship.x = (self.ship.x as i64 * self.wq as i64 / old_wq as i64) as i32;
            self.ship.y = (self.ship.y as i64 * self.hq as i64 / old_hq as i64) as i32;
            self.ufo.on = false;
            i = 0;
            while i < MAX_SHOTS {
                self.shots[i].life = 0;
                i += 1;
            }
            i = 0;
            while i < MAX_USHOTS {
                self.ushots[i].life = 0;
                i += 1;
            }
            i = 0;
            while i < MAX_PARTS {
                self.parts[i].life = 0;
                i += 1;
            }
        }
        if self.backbuf {
            x.free_canvas(self.layer);
            self.layer = x.canvas(self.w, self.h);
            self.ov_key.clear(); // draw the layer again
        }
        // all black, and nothing of the last frame left to erase
        x.color(self.black);
        x.fill_rect(0, 0, self.w, self.h);
        for v in &mut self.segs {
            v.clear();
        }
    }

    fn key(&mut self, down: bool, k: i32) {
        let mut k = k;
        if k >= 'A' as i32 && k <= 'Z' as i32 {
            k += 32;
        }
        if k == x11::K_LEFT || k == 'a' as i32 {
            self.keys.left = down;
            self.taps.left = self.taps.left || down;
        } else if k == x11::K_RIGHT || k == 'd' as i32 {
            self.keys.right = down;
            self.taps.right = self.taps.right || down;
        } else if k == x11::K_UP || k == 'w' as i32 {
            self.keys.thrust = down;
            self.taps.thrust = self.taps.thrust || down;
        } else if k == ' ' as i32 || k == x11::K_CONTROL_L || k == x11::K_CONTROL_R {
            if down && !self.keys.fire {
                self.taps.fire_edge = true;
            }
            self.keys.fire = down;
        } else if k == x11::K_DOWN || k == 's' as i32 || k == 'h' as i32 {
            if down {
                self.taps.hyper_edge = true;
            }
        }
    }

    /// Take the events waiting; true to quit.
    fn events(&mut self, x: &mut X) -> bool {
        loop {
            let e = match x.event() {
                Some(e) => e,
                None => return false,
            };
            if e.kind == x11::EV_CLOSE {
                return true;
            } else if e.kind == x11::EV_RESIZE {
                self.layout(x);
            } else if e.kind == x11::EV_KEY_DOWN {
                let k = e.key;
                let start = k == ' ' as i32 || k == x11::K_RETURN || k == x11::K_KP_ENTER;
                if k == 'q' as i32 || k == 'Q' as i32 || k == x11::K_ESCAPE {
                    return true;
                } else if (k == 'p' as i32 || k == 'P' as i32) && self.state == PLAY {
                    self.paused = !self.paused;
                } else if start && (self.state == TITLE || (self.state == OVER && self.over_for > 20)) {
                    self.demo = false;
                    self.new_game();
                    // start with nothing held; this press doesn't fire
                    self.keys = CTL_NONE;
                    self.taps = CTL_NONE;
                } else {
                    self.key(true, k);
                }
            } else if e.kind == x11::EV_KEY_UP {
                self.key(false, e.key);
            }
        }
    }
}

fn main() {
    let mut g = Game::new();
    let mut frames: i64 = -1;
    let mut display: Option<String> = None;
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "-demo" {
            g.demo = true;
        } else if args[i] == "-frames" && i + 1 < args.len() {
            i += 1;
            frames = args[i].parse::<i64>().unwrap_or(0);
        } else if !args[i].starts_with("-") {
            display = Some(args[i].clone());
        } else {
            eprintln!("usage: xasteroids [-demo] [-frames N] [DISPLAY]");
            std::process::exit(2);
        }
        i += 1;
    }
    g.rng ^= (x11::now_ms() as u32).wrapping_mul(2654435761);
    if g.rng == 0 {
        g.rng = 1;
    }

    let mut x = match X::open(display) {
        Some(x) => x,
        None => std::process::exit(1),
    };
    g.black = x.rgb(0, 0, 0);
    x.background(g.black);
    let (mut w, mut h) = (640, 480);
    if x.screen_w > 0 && x.screen_h > 0 && (x.screen_w < w || x.screen_h < h) {
        w = x.screen_w;
        h = x.screen_h;
    }
    let win = x.window("xasteroids", w, h);
    g.backbuf = x.frame() != win; // glass: drawn in the window itself
    g.group_px = [
        x.rgb(170, 170, 170),
        x.rgb(85, 255, 85),
        x.rgb(255, 85, 255),
        x.rgb(255, 85, 85),
        x.rgb(255, 255, 85),
        x.rgb(255, 255, 255),
    ];
    g.layout(&mut x);

    // the title screen: rocks drift and the computer flies
    g.start_level();
    g.place_ship();
    if g.demo {
        g.new_game();
    }

    let t0 = x11::now_ms();
    let mut next = t0;
    let mut busy: i64 = 0;
    let mut f: i64 = 0;
    let mut done = false;
    while !done && f != frames {
        if g.events(&mut x) {
            break;
        }
        let t = x11::now_ms();
        let mut k = 0;
        while k < STEPS {
            g.step();
            k += 1;
        }
        g.draw();
        g.show(&mut x);
        x.fence(); // at most one frame ahead of the server
        busy += x11::now_ms() - t;
        f += 1;

        // wait for the next frame's time, taking events as they come
        next += FRAME_MS;
        let mut t = x11::now_ms();
        if t > next + 4 * FRAME_MS {
            next = t; // far behind: don't hurry to catch up
        }
        while t < next && !done {
            x.wait(next - t);
            done = g.events(&mut x);
            t = x11::now_ms();
        }
    }
    if frames > 0 && f > 0 {
        eprintln!(
            "xasteroids: {} frames in {} ms, {} ms a frame busy, {} bytes a frame",
            f,
            x11::now_ms() - t0,
            busy / f,
            x.sent / f as u64
        );
    }
    x.close();
}
