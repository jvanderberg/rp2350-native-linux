//@ milestone: M6
// WORKAROUND COPY of tests/ports/wc.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P8 = G40.
// Remove it when tests/ports/wc.rs passes as written.
// wc: count lines, words, chars and bytes on stdin, like `wc -lwmc`, plus
// the longest line (`wc -L`) and a per-line breakdown with -v.
//@ run-args: -v
use std::env;
use std::io::{self, Read};
use std::process;

#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Counts {
    lines: usize,
    words: usize,
    chars: usize,
    bytes: usize,
    longest: usize,
}

impl Counts {
    fn of(text: &str) -> Counts {
        let mut c = Counts::default();
        c.bytes = text.len();
        c.chars = text.chars().count();
        c.lines = text.chars().filter(|&c| c == '\n').count();
        c.words = text.split_whitespace().count();
        c.longest = text.lines().map(|l| l.chars().count()).max().unwrap_or(0);
        c
    }

    fn add(&mut self, other: &Counts) {
        self.lines += other.lines;
        self.words += other.words;
        self.chars += other.chars;
        self.bytes += other.bytes;
        self.longest = self.longest.max(other.longest);
    }
}

impl std::fmt::Display for Counts {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "{:>7} {:>7} {:>7} {:>7} {:>7}",
            self.lines, self.words, self.chars, self.bytes, self.longest
        )
    }
}

fn usage() -> ! {
    eprintln!("usage: wc [-v]");
    process::exit(2);
}

fn main() {
    let mut verbose = false;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "-v" => verbose = true,
            _ => usage(),
        }
    }

    let mut input = String::new();
    if let Err(e) = io::stdin().read_to_string(&mut input) {
        eprintln!("wc: {}", e);
        process::exit(1);
    }

    let mut total = Counts::default();
    for (i, line) in input.lines().enumerate() {
        let c = Counts::of(line);
        if verbose {
            println!("{:>4}: {}  {:?}", i + 1, c, line.trim_end());
        }
        total.add(&c);
    }
    let whole = Counts::of(&input);

    assert_eq!(whole.words, total.words);
    println!("  lines   words   chars   bytes longest");
    println!("{}", whole);
    if whole != total {
        println!("(per-line longest {} vs whole {})", total.longest, whole.longest);
    }
}
