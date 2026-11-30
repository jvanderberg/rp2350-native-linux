//@ milestone: M6
// real_sudoku: a copy of rsc/tests/ports/sudoku.rs (worker P's ports; keep the two in step).
// sudoku: solve puzzles from stdin, one per line (81 cells, '.' or '0' for
// a blank; '#' starts a comment). The grid is a [[u8; 9]; 9] with u16
// candidate bitmasks per row, column and box; a propagation pass fills
// naked and hidden singles, then a backtracking search picks the cell with
// the fewest candidates. FromStr and Display for the grid, a const fn for
// the box index, and counts of guesses and backtracks per puzzle.
use std::fmt;
use std::io::{self, BufRead};
use std::str::FromStr;

const ALL: u16 = 0b1_1111_1111;

const fn box_of(r: usize, c: usize) -> usize {
    (r / 3) * 3 + c / 3
}

#[derive(Clone, PartialEq, Eq)]
struct Grid {
    cells: [[u8; 9]; 9],
    rows: [u16; 9],
    cols: [u16; 9],
    boxes: [u16; 9],
}

#[derive(Debug, PartialEq)]
enum ParseError {
    Length(usize),
    Char(usize, char),
    Conflict { row: usize, col: usize, digit: u8 },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ParseError::Length(n) => write!(f, "expected 81 cells, got {}", n),
            ParseError::Char(i, c) => write!(f, "bad character {:?} at cell {}", c, i),
            ParseError::Conflict { row, col, digit } => write!(f, "digit {} repeats at r{}c{}", digit, row + 1, col + 1),
        }
    }
}

impl FromStr for Grid {
    type Err = ParseError;
    fn from_str(s: &str) -> Result<Grid, ParseError> {
        let cells: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
        if cells.len() != 81 {
            return Err(ParseError::Length(cells.len()));
        }
        let mut g = Grid::empty();
        for (i, &ch) in cells.iter().enumerate() {
            let d = match ch {
                '.' | '0' => continue,
                '1'..='9' => ch as u8 - b'0',
                _ => return Err(ParseError::Char(i, ch)),
            };
            let (r, c) = (i / 9, i % 9);
            if g.candidates(r, c) & bit(d) == 0 {
                return Err(ParseError::Conflict { row: r, col: c, digit: d });
            }
            g.place(r, c, d);
        }
        Ok(g)
    }
}

impl fmt::Display for Grid {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (r, row) in self.cells.iter().enumerate() {
            if r > 0 && r % 3 == 0 {
                writeln!(f, "------+-------+------")?;
            }
            let parts: Vec<String> = row
                .chunks(3)
                .map(|tri| tri.iter().map(|&d| if d == 0 { ".".to_string() } else { d.to_string() }).collect::<Vec<_>>().join(" "))
                .collect();
            writeln!(f, "{}", parts.join(" | "))?;
        }
        Ok(())
    }
}

fn bit(d: u8) -> u16 {
    1 << (d - 1)
}

#[derive(Default, Debug)]
struct Stats {
    guesses: u32,
    backtracks: u32,
    singles: u32,
}

impl Grid {
    fn empty() -> Grid {
        Grid { cells: [[0; 9]; 9], rows: [0; 9], cols: [0; 9], boxes: [0; 9] }
    }

    fn candidates(&self, r: usize, c: usize) -> u16 {
        !(self.rows[r] | self.cols[c] | self.boxes[box_of(r, c)]) & ALL
    }

    fn place(&mut self, r: usize, c: usize, d: u8) {
        self.cells[r][c] = d;
        self.rows[r] |= bit(d);
        self.cols[c] |= bit(d);
        self.boxes[box_of(r, c)] |= bit(d);
    }

    fn blanks(&self) -> usize {
        self.cells.iter().flatten().filter(|&&d| d == 0).count()
    }

    fn is_solved(&self) -> bool {
        self.rows.iter().chain(&self.cols).chain(&self.boxes).all(|&m| m == ALL)
    }

    /// Fill naked singles (a cell with one candidate) and hidden singles (a
    /// digit with one place in a row) until nothing changes. False if some
    /// blank cell has no candidates left.
    fn propagate(&mut self, stats: &mut Stats) -> bool {
        loop {
            let mut changed = false;
            for r in 0..9 {
                for c in 0..9 {
                    if self.cells[r][c] != 0 {
                        continue;
                    }
                    let cand = self.candidates(r, c);
                    match cand.count_ones() {
                        0 => return false,
                        1 => {
                            self.place(r, c, cand.trailing_zeros() as u8 + 1);
                            stats.singles += 1;
                            changed = true;
                        }
                        _ => {}
                    }
                }
            }
            for r in 0..9 {
                for d in 1..=9u8 {
                    if self.rows[r] & bit(d) != 0 {
                        continue;
                    }
                    let spots: Vec<usize> = (0..9).filter(|&c| self.cells[r][c] == 0 && self.candidates(r, c) & bit(d) != 0).collect();
                    match spots[..] {
                        [] => return false,
                        [c] => {
                            self.place(r, c, d);
                            stats.singles += 1;
                            changed = true;
                        }
                        _ => {}
                    }
                }
            }
            if !changed {
                return true;
            }
        }
    }

    fn best_cell(&self) -> Option<(usize, usize, u16)> {
        (0..81)
            .map(|i| (i / 9, i % 9))
            .filter(|&(r, c)| self.cells[r][c] == 0)
            .map(|(r, c)| (r, c, self.candidates(r, c)))
            .min_by_key(|&(_, _, m)| m.count_ones())
    }
}

fn solve(g: &mut Grid, stats: &mut Stats) -> bool {
    if !g.propagate(stats) {
        return false;
    }
    let Some((r, c, mut cand)) = g.best_cell() else {
        return g.is_solved();
    };
    while cand != 0 {
        let d = cand.trailing_zeros() as u8 + 1;
        cand &= cand - 1;
        let saved = g.clone();
        g.place(r, c, d);
        stats.guesses += 1;
        if solve(g, stats) {
            return true;
        }
        *g = saved;
        stats.backtracks += 1;
    }
    false
}

fn main() {
    let stdin = io::stdin();
    let mut solved = 0;
    let mut total = Stats::default();
    for (n, line) in stdin.lock().lines().enumerate() {
        let line = line.expect("read");
        let text = line.split('#').next().unwrap_or("").trim();
        if text.is_empty() {
            continue;
        }
        print!("puzzle {}: ", n + 1);
        let mut g: Grid = match text.parse() {
            Ok(g) => g,
            Err(e) => {
                println!("rejected: {}", e);
                continue;
            }
        };
        let givens = 81 - g.blanks();
        let start = g.clone();
        let mut stats = Stats::default();
        if solve(&mut g, &mut stats) {
            solved += 1;
            let kept = (0..9).all(|r| (0..9).all(|c| start.cells[r][c] == 0 || start.cells[r][c] == g.cells[r][c]));
            println!("{} givens, solved ({:?}), givens kept: {}", givens, stats, kept);
            print!("{}", g);
        } else {
            println!("{} givens, no solution ({:?})", givens, stats);
        }
        total.guesses += stats.guesses;
        total.backtracks += stats.backtracks;
        total.singles += stats.singles;
    }
    println!("solved {}; totals {:?}", solved, total);
    println!("box_of(4, 7) = {}, box_of(8, 8) = {}", box_of(4, 7), box_of(8, 8));
    let one = Grid::empty().candidates(0, 0);
    println!("empty candidates {:#011b} ({} of them)", one, one.count_ones());
}
