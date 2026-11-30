//@ milestone: M6
// real_asteroids: a copy of rsc/tests/ports/asteroids.rs (worker P's ports; keep the two in step).
// asteroids: a port of extras/games/asteroids.c's game (16.16 fixed-point
// physics on a wrapping world, rocks that split, shots, particles, waves,
// extra lives), written with Vecs, enums and retain instead of fixed
// arrays. The terminal and keyboard are replaced by an autopilot and a
// text frame, so a run is deterministic:
//   asteroids FRAMES COLS ROWS SEED [EVERY]   prints a frame every EVERY frames
//@ run-args: 3000 60 20 7 1000
use std::env;
use std::fmt;

const FP: i32 = 65536;
const MAX_ROCKS: usize = 48;
const MAX_SHOTS: usize = 4;
const MAX_PARTS: usize = 64;
const SHOT_LIFE: i32 = 22;
const START_LIVES: i32 = 3;
const EXTRA_LIFE: i32 = 5000;

const DIRX: [i32; 8] = [0, 46341, 65536, 46341, 0, -46341, -65536, -46341];
const DIRY: [i32; 8] = [-65536, -46341, 0, 46341, 65536, 46341, 0, -46341];
const SHIP_ASCII: [char; 8] = ['^', '/', '>', '\\', 'v', '/', '<', '\\'];
const ROCK_R: [i32; 4] = [0, 52000, 92000, 150000];
const ROCK_SPD: [i32; 4] = [0, 10500, 7200, 4600];
const ROCK_PTS: [i32; 4] = [0, 100, 50, 20];

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Play,
    Dead { timer: i32 },
    Over,
}

#[derive(Debug, Clone, Copy)]
struct Body {
    x: i32,
    y: i32,
    vx: i32,
    vy: i32,
}

#[derive(Debug, Clone)]
struct Rock {
    at: Body,
    size: usize,
    variant: usize,
}

#[derive(Debug, Clone)]
struct Shot {
    at: Body,
    life: i32,
}

#[derive(Debug, Clone)]
struct Part {
    at: Body,
    life: i32,
    ch: char,
}

struct Ship {
    at: Body,
    dir: usize,
    burn: i32,
    safe: i32,
}

struct Rng(u32);

impl Rng {
    fn rnd(&mut self, n: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 % n as u32) as i32
    }
}

fn wrap(v: i32, size: i32) -> i32 {
    v.rem_euclid(size)
}

fn wdelta(a: i32, b: i32, size: i32) -> i32 {
    let d = a - b;
    if d > size / 2 {
        d - size
    } else if d < -size / 2 {
        d + size
    } else {
        d
    }
}

struct Game {
    cols: i32,
    rows: i32,
    w: i32,
    h: i32,
    rocks: Vec<Rock>,
    shots: Vec<Shot>,
    parts: Vec<Part>,
    ship: Ship,
    state: State,
    score: i32,
    best: i32,
    lives: i32,
    level: i32,
    next_extra: i32,
    wave_wait: i32,
    frame: u32,
    rng: Rng,
    log: Vec<String>,
}

impl Game {
    fn new(cols: i32, rows: i32, seed: u32) -> Game {
        let (w, h) = (cols * (FP / 2), (rows - 1) * FP);
        let mut g = Game {
            cols,
            rows,
            w,
            h,
            rocks: Vec::new(),
            shots: Vec::new(),
            parts: Vec::new(),
            ship: Ship { at: Body { x: w / 2, y: h / 2, vx: 0, vy: 0 }, dir: 0, burn: 0, safe: 50 },
            state: State::Play,
            score: 0,
            best: 0,
            lives: START_LIVES,
            level: 1,
            next_extra: EXTRA_LIFE,
            wave_wait: 0,
            frame: 0,
            rng: Rng(seed | 1),
            log: Vec::new(),
        };
        g.start_wave();
        g
    }

    fn within(&self, a: &Body, b: &Body, r: i32) -> bool {
        let dx = wdelta(a.x, b.x, self.w) >> 8;
        let dy = wdelta(a.y, b.y, self.h) >> 8;
        let r = r >> 8;
        dx * dx + dy * dy < r * r
    }

    fn reset_ship(&mut self) {
        self.ship = Ship { at: Body { x: self.w / 2, y: self.h / 2, vx: 0, vy: 0 }, dir: 0, burn: 0, safe: 50 };
    }

    fn add_rock(&mut self, x: i32, y: i32, size: usize) {
        if self.rocks.len() >= MAX_ROCKS {
            return;
        }
        let sp = ROCK_SPD[size] + self.level.min(10) * 400;
        let variant = self.rng.rnd(2) as usize;
        let (vx, vy) = loop {
            let vx = self.rng.rnd(2 * sp + 1) - sp;
            let vy = self.rng.rnd(2 * sp + 1) - sp;
            if vx.abs() + vy.abs() >= sp {
                break (vx, vy);
            }
        };
        self.rocks.push(Rock { at: Body { x, y, vx, vy }, size, variant });
    }

    fn start_wave(&mut self) {
        let n = (3 + self.level).min(9);
        let keep = self.w.min(self.h) / 3;
        for _ in 0..n {
            let mut tries = 0;
            let (x, y) = loop {
                let p = Body { x: self.rng.rnd(self.w), y: self.rng.rnd(self.h), vx: 0, vy: 0 };
                tries += 1;
                if !self.within(&p, &self.ship.at, keep) || tries >= 50 {
                    break (p.x, p.y);
                }
            };
            self.add_rock(x, y, 3);
        }
        self.log.push(format!("frame {}: wave {} with {} rocks", self.frame, self.level, self.rocks.len()));
    }

    fn burst(&mut self, x: i32, y: i32, n: usize) {
        const BITS: [char; 6] = ['.', ',', '\'', '`', '*', '+'];
        for _ in 0..n {
            if self.parts.len() >= MAX_PARTS {
                break;
            }
            let vx = self.rng.rnd(40001) - 20000;
            let vy = self.rng.rnd(40001) - 20000;
            let life = 6 + self.rng.rnd(12);
            let ch = BITS[self.rng.rnd(BITS.len() as i32) as usize];
            self.parts.push(Part { at: Body { x, y, vx, vy }, life, ch });
        }
    }

    fn add_score(&mut self, pts: i32) {
        self.score += pts;
        if self.score >= self.next_extra {
            self.next_extra += EXTRA_LIFE;
            if self.lives < 6 {
                self.lives += 1;
                self.log.push(format!("frame {}: extra ship ({})", self.frame, self.lives));
            }
        }
        self.best = self.best.max(self.score);
    }

    fn fire(&mut self) {
        if self.state != State::Play || self.shots.len() >= MAX_SHOTS {
            return;
        }
        let (d, s) = (self.ship.dir, &self.ship.at);
        let at = Body {
            x: wrap(s.x + DIRX[d] / 2, self.w),
            y: wrap(s.y + DIRY[d] / 2, self.h),
            vx: s.vx + DIRX[d] / 10 * 9,
            vy: s.vy + DIRY[d] / 10 * 9,
        };
        self.shots.push(Shot { at, life: SHOT_LIFE });
    }

    fn step_body(b: &mut Body, w: i32, h: i32) {
        b.x = wrap(b.x + b.vx, w);
        b.y = wrap(b.y + b.vy, h);
    }

    fn step(&mut self) {
        self.frame += 1;
        let (w, h) = (self.w, self.h);
        for p in self.parts.iter_mut() {
            p.life -= 1;
            Self::step_body(&mut p.at, w, h);
        }
        self.parts.retain(|p| p.life > 0);
        for r in &mut self.rocks {
            Self::step_body(&mut r.at, w, h);
        }

        // Shots: move, then the first rock each one touches is hit.
        let mut hits = Vec::new();
        for s in &mut self.shots {
            s.life -= 1;
            Self::step_body(&mut s.at, w, h);
        }
        for si in 0..self.shots.len() {
            if self.shots[si].life <= 0 {
                continue;
            }
            let shot = self.shots[si].at;
            if let Some(ri) = (0..self.rocks.len()).find(|&ri| {
                !hits.contains(&ri) && self.within(&shot, &self.rocks[ri].at, ROCK_R[self.rocks[ri].size])
            }) {
                self.shots[si].life = 0;
                hits.push(ri);
            }
        }
        self.shots.retain(|s| s.life > 0);
        hits.sort_unstable();
        for &ri in hits.iter().rev() {
            let rock = self.rocks.remove(ri);
            self.add_score(ROCK_PTS[rock.size]);
            self.burst(rock.at.x, rock.at.y, 3 + rock.size * 2);
            if rock.size > 1 {
                self.add_rock(rock.at.x, rock.at.y, rock.size - 1);
                self.add_rock(rock.at.x, rock.at.y, rock.size - 1);
            }
        }

        match self.state {
            State::Play => {
                self.step_ship();
                if self.ship.safe == 0 {
                    let ship = self.ship.at;
                    if self.rocks.iter().any(|r| self.within(&ship, &r.at, ROCK_R[r.size] + 30000)) {
                        self.kill_ship();
                    }
                }
            }
            State::Dead { timer } if timer <= 1 => {
                self.reset_ship();
                self.state = State::Play;
            }
            State::Dead { timer } => self.state = State::Dead { timer: timer - 1 },
            State::Over => {}
        }

        if self.rocks.is_empty() && self.state != State::Over {
            self.wave_wait += 1;
            if self.wave_wait > 40 {
                self.wave_wait = 0;
                self.level += 1;
                self.start_wave();
            }
        }
    }

    fn step_ship(&mut self) {
        let limit = 45000 >> 8;
        let s = &mut self.ship;
        if s.burn > 0 {
            s.burn -= 1;
            s.at.vx += DIRX[s.dir] >> 5;
            s.at.vy += DIRY[s.dir] >> 5;
        }
        s.at.vx -= s.at.vx / 128;
        s.at.vy -= s.at.vy / 128;
        while (s.at.vx >> 8) * (s.at.vx >> 8) + (s.at.vy >> 8) * (s.at.vy >> 8) > limit * limit {
            s.at.vx -= s.at.vx / 16;
            s.at.vy -= s.at.vy / 16;
        }
        Self::step_body(&mut s.at, self.w, self.h);
        s.safe = (s.safe - 1).max(0);
    }

    fn kill_ship(&mut self) {
        let (x, y) = (self.ship.at.x, self.ship.at.y);
        self.burst(x, y, 16);
        self.lives -= 1;
        self.state = if self.lives <= 0 { State::Over } else { State::Dead { timer: 30 } };
        self.log.push(format!("frame {}: ship lost, {} left, score {}", self.frame, self.lives, self.score));
    }

    /// The autopilot: turn toward the nearest rock, fire when roughly
    /// aligned, thrust away when one gets close.
    fn autopilot(&mut self) {
        if self.state != State::Play {
            return;
        }
        let ship = self.ship.at;
        let nearest = self
            .rocks
            .iter()
            .map(|r| {
                let dx = wdelta(r.at.x, ship.x, self.w) >> 8;
                let dy = wdelta(r.at.y, ship.y, self.h) >> 8;
                (dx * dx + dy * dy, dx, dy)
            })
            .min();
        let Some((dist2, dx, dy)) = nearest else { return };
        let want = (0..8)
            .max_by_key(|&d| (DIRX[d] >> 8) * dx + (DIRY[d] >> 8) * dy)
            .unwrap();
        if want != self.ship.dir {
            let cw = (want + 8 - self.ship.dir) % 8;
            self.ship.dir = if cw <= 4 { (self.ship.dir + 1) % 8 } else { (self.ship.dir + 7) % 8 };
        } else if self.frame % 3 == 0 {
            self.fire();
        }
        if dist2 < (120000 >> 8) * (120000 >> 8) && self.ship.burn == 0 {
            self.ship.dir = (self.ship.dir + 4) % 8;
            self.ship.burn = 4;
        }
    }
}

impl fmt::Display for Game {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (cols, rows) = (self.cols as usize, self.rows as usize);
        let mut grid = vec![vec![' '; cols]; rows];
        let mut plot = |col: i32, row: i32, ch: char| {
            let r = (wrap(row, self.rows - 1) + 1) as usize;
            grid[r][wrap(col, self.cols) as usize] = ch;
        };
        for p in &self.parts {
            plot((p.at.x * 2) >> 16, p.at.y >> 16, p.ch);
        }
        for r in &self.rocks {
            let ch = match (r.size, r.variant) {
                (3, _) => '@',
                (2, 0) => 'O',
                (2, _) => '0',
                _ => 'o',
            };
            let (cx, cy) = ((r.at.x * 2) >> 16, r.at.y >> 16);
            let rad = r.size as i32 - 1;
            for dy in -rad..rad + 1 {
                for dx in -2 * rad..2 * rad + 1 {
                    plot(cx + dx, cy + dy, ch);
                }
            }
        }
        for s in &self.shots {
            plot((s.at.x * 2) >> 16, s.at.y >> 16, '*');
        }
        if self.state == State::Play {
            plot((self.ship.at.x * 2) >> 16, self.ship.at.y >> 16, SHIP_ASCII[self.ship.dir]);
        }
        let hud = format!(" SCORE {:06}   WAVE {}   BEST {:06}   SHIPS {}", self.score, self.level, self.best, "^".repeat(self.lives.max(0) as usize));
        for (c, ch) in hud.chars().take(cols).enumerate() {
            grid[0][c] = ch;
        }
        if self.state == State::Over {
            let msg = "  G A M E   O V E R  ";
            let start = (cols - msg.len()) / 2;
            for (i, ch) in msg.chars().enumerate() {
                grid[rows / 2][start + i] = ch;
            }
        }
        for row in grid {
            writeln!(f, "|{}|", row.into_iter().collect::<String>())?;
        }
        Ok(())
    }
}

fn main() {
    let args: Vec<i64> = env::args().skip(1).map(|a| a.parse().expect("number")).collect();
    let (frames, cols, rows, seed) = (args[0] as u32, args[1] as i32, args[2] as i32, args[3] as u32);
    let every = args.get(4).copied().unwrap_or(0) as u32;
    let mut g = Game::new(cols, rows, seed);
    for _ in 0..frames {
        g.autopilot();
        g.step();
        if every > 0 && g.frame % every == 0 {
            println!("frame {}:\n{}", g.frame, g);
        }
        if g.state == State::Over {
            break;
        }
    }
    for line in &g.log {
        println!("{}", line);
    }
    println!(
        "after {} frames: {:?}, score {}, wave {}, {} rocks, {} shots, {} particles",
        g.frame,
        g.state,
        g.score,
        g.level,
        g.rocks.len(),
        g.shots.len(),
        g.parts.len()
    );
}
