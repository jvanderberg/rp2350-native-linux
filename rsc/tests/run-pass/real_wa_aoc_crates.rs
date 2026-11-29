//@ milestone: M6
// WORKAROUND COPY of tests/ports/aoc_crates.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, R1 = 3.7.4, R2 = G63, P5 = G37, P7 = G38, P21 = done on rsc6/std, P34 = G71, P35 = G72, D1 = 3.4 dyn.
// Remove it when tests/ports/aoc_crates.rs passes as written.
// aoc_crates: an Advent-of-Code-style puzzle in two parts. The input is a
// drawing of crate stacks, a blank line, then "move N from A to B" lines.
// Parse the drawing column by column, parse each move into a struct with
// FromStr, simulate both crane models, and print the tops. Then a second
// puzzle on the same input: monkeys passing items (a struct per block,
// closures for the operations, a round loop, sort by activity).
use std::fmt;
use std::io::{self, Read};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Move {
    count: usize,
    from: usize,
    to: usize,
}

#[derive(Debug, PartialEq)]
enum MoveError {
    Shape(String),
    Number(String),
}

impl FromStr for Move {
    type Err = MoveError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let words: Vec<&str> = s.split_whitespace().collect();
        match words.as_slice() {
            ["move", n, "from", a, "to", b] => {
                let num = |w: &str| w.parse::<usize>().map_err(|_| MoveError::Number(w.to_string()));
                Ok(Move { count: num(n)?, from: num(a)? - 1, to: num(b)? - 1 })
            }
            _ => Err(MoveError::Shape(s.to_string())),
        }
    }
}

#[derive(Clone)]
struct Stacks(Vec<Vec<char>>);

impl Stacks {
    fn parse(drawing: &str) -> Stacks {
        let mut lines: Vec<&str> = drawing.lines().collect();
        let labels = lines.pop().expect("label line");
        let n = labels.split_whitespace().count();
        let mut stacks = vec![Vec::new(); n];
        for line in lines.iter().rev() {
            let bytes = line.as_bytes();
            for (i, stack) in stacks.iter_mut().enumerate() {
                match bytes.get(1 + 4 * i) {
                    Some(&b) if (b as char).is_ascii_uppercase() => stack.push(b as char),
                    _ => {}
                }
            }
        }
        Stacks(stacks)
    }

    fn apply(&mut self, m: &Move, keep_order: bool) {
        let from = &mut self.0[m.from];
        let at = from.len() - m.count;
        let mut moved: Vec<char> = from[at..].to_vec();
        from.truncate(at);
        if !keep_order {
            moved.reverse();
        }
        self.0[m.to].extend(moved);
    }

    fn tops(&self) -> String {
        self.0.iter().filter_map(|s| s.last()).collect()
    }
}

impl fmt::Display for Stacks {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let height = self.0.iter().map(Vec::len).max().unwrap_or(0);
        for row in (0..height).rev() {
            let line: Vec<String> = self
                .0
                .iter()
                .map(|s| s.get(row).map_or("   ".to_string(), |c| format!("[{}]", c)))
                .collect();
            writeln!(f, "{}", join(&line, " ").trim_end())?;
        }
        let labels: Vec<String> = (1..self.0.len() + 1).map(|i| format!(" {} ", i)).collect();
        write!(f, "{}", join(&labels, " "))
    }
}

struct Monkey {
    items: Vec<u64>,
    op: Op,
    test: u64,
    if_true: usize,
    if_false: usize,
    inspected: usize,
}

fn monkeys(relief: bool, rounds: usize) -> Vec<usize> {
    let mut ms = vec![
        Monkey { items: vec![79, 98], op: Op::Mul(19), test: 23, if_true: 2, if_false: 3, inspected: 0 },
        Monkey { items: vec![54, 65, 75, 74], op: Op::Add(6), test: 19, if_true: 2, if_false: 0, inspected: 0 },
        Monkey { items: vec![79, 60, 97], op: Op::Square, test: 13, if_true: 1, if_false: 3, inspected: 0 },
        Monkey { items: vec![74], op: Op::Add(3), test: 17, if_true: 0, if_false: 1, inspected: 0 },
    ];
    let modulus: u64 = ms.iter().map(|m| m.test).product();
    for _ in 0..rounds {
        for i in 0..ms.len() {
            let items = std::mem::replace(&mut ms[i].items, Vec::new());
            ms[i].inspected += items.len();
            for item in items {
                let mut w = ms[i].op.apply(item);
                if relief {
                    w /= 3;
                } else {
                    w %= modulus;
                }
                let target = if w % ms[i].test == 0 { ms[i].if_true } else { ms[i].if_false };
                ms[target].items.push(w);
            }
        }
    }
    let mut counts: Vec<usize> = ms.iter().map(|m| m.inspected).collect();
    counts.sort_by(|a, b| b.cmp(a));
    counts
}

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let (drawing, moves_text) = input.split_once("\n\n").expect("blank line");
    let start = Stacks::parse(drawing);
    println!("{}\n", start);

    let mut moves = Vec::new();
    for (i, line) in moves_text.lines().enumerate() {
        match line.parse::<Move>() {
            Ok(m) => moves.push(m),
            Err(e) => println!("line {}: skipped {:?}", i + 1, e),
        }
    }
    println!("{} moves, {} crates moved in all", moves.len(), moves.iter().map(|m| m.count).sum::<usize>());

    for (part, keep) in [(1, false), (2, true)] {
        let mut s = start.clone();
        for m in &moves {
            s.apply(m, keep);
        }
        println!("part {}: {}", part, s.tops());
        if part == 2 {
            println!("{}", s);
        }
    }

    let a = monkeys(true, 20);
    println!("monkeys, 20 rounds: {:?} business {}", a, a[0] * a[1]);
    let b = monkeys(false, 1000);
    println!("monkeys, 1000 rounds: {:?} business {}", b, b[0] as u64 * b[1] as u64);
}
fn join(v: &[String], sep: &str) -> String { let mut o = String::new(); for (i, s) in v.iter().enumerate() { if i > 0 { o.push_str(sep); } o.push_str(s); } o }
enum Op { Mul(u64), Add(u64), Square }
impl Op { fn apply(&self, x: u64) -> u64 { match self { Op::Mul(k) => x * k, Op::Add(k) => x + k, Op::Square => x * x } } }
