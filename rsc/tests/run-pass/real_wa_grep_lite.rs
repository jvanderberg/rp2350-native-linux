//@ milestone: M6
// WORKAROUND COPY of tests/ports/grep_lite.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, R1 = 3.7.4, P20 = G56.
// Remove it when tests/ports/grep_lite.rs passes as written.
// grep_lite: search stdin (or files) for a pattern with a tiny regex engine
// (literal chars, '.', '*', '^', '$', character classes [a-z] and [^...]),
// with -i, -v, -n, -c and -o, the way `grep` takes them.
//@ run-args: -n -i ^th.*[aeiou]s$ input.txt -
use std::env;
use std::fs;
use std::io::{self, BufRead};
use std::process;

#[derive(Debug, Clone, PartialEq)]
enum Atom {
    Lit(char),
    Any,
    Class { negated: bool, ranges: Vec<(char, char)> },
}

#[derive(Debug, Clone)]
struct Piece {
    atom: Atom,
    star: bool,
}

#[derive(Debug)]
struct Regex {
    anchored_start: bool,
    anchored_end: bool,
    pieces: Vec<Piece>,
    fold: bool,
}

impl Atom {
    fn matches(&self, c: char, fold: bool) -> bool {
        let c = if fold { c.to_ascii_lowercase() } else { c };
        match self {
            Atom::Lit(l) => *l == c,
            Atom::Any => true,
            Atom::Class { negated, ranges } => {
                let hit = ranges.iter().any(|&(lo, hi)| lo <= c && c <= hi);
                hit != *negated
            }
        }
    }
}

impl Regex {
    fn parse(pat: &str, fold: bool) -> Result<Regex, String> {
        let mut chars: Vec<char> = pat.chars().collect();
        if fold {
            chars = chars.iter().map(|c| c.to_ascii_lowercase()).collect();
        }
        let mut i = 0;
        let anchored_start = chars.first() == Some(&'^');
        if anchored_start {
            i = 1;
        }
        let mut anchored_end = false;
        let mut pieces = Vec::new();
        while i < chars.len() {
            let c = chars[i];
            let atom = match c {
                '$' if i == chars.len() - 1 => {
                    anchored_end = true;
                    i += 1;
                    continue;
                }
                '.' => Atom::Any,
                '[' => {
                    i += 1;
                    let negated = chars.get(i) == Some(&'^');
                    if negated {
                        i += 1;
                    }
                    let mut ranges = Vec::new();
                    while i < chars.len() && chars[i] != ']' {
                        let lo = chars[i];
                        if i + 2 < chars.len() && chars[i + 1] == '-' && chars[i + 2] != ']' {
                            ranges.push((lo, chars[i + 2]));
                            i += 3;
                        } else {
                            ranges.push((lo, lo));
                            i += 1;
                        }
                    }
                    if i == chars.len() {
                        return Err(format!("unterminated class in {:?}", pat));
                    }
                    Atom::Class { negated, ranges }
                }
                '\\' => {
                    i += 1;
                    Atom::Lit(*chars.get(i).ok_or("trailing backslash")?)
                }
                '*' => return Err(format!("nothing to repeat at {}", i)),
                c => Atom::Lit(c),
            };
            i += 1;
            let star = chars.get(i) == Some(&'*');
            if star {
                i += 1;
            }
            pieces.push(Piece { atom, star });
        }
        Ok(Regex { anchored_start, anchored_end, pieces, fold })
    }

    /// Match pieces[p..] against text[t..]; returns the end of the match.
    fn match_here(&self, p: usize, text: &[char], t: usize) -> Option<usize> {
        if p == self.pieces.len() {
            return if !self.anchored_end || t == text.len() { Some(t) } else { None };
        }
        let piece = &self.pieces[p];
        if piece.star {
            // Greedy: take as many as possible, then back off.
            let mut n = t;
            while n < text.len() && piece.atom.matches(text[n], self.fold) {
                n += 1;
            }
            loop {
                if let Some(end) = self.match_here(p + 1, text, n) {
                    return Some(end);
                }
                if n == t {
                    return None;
                }
                n -= 1;
            }
        }
        if t < text.len() && piece.atom.matches(text[t], self.fold) {
            self.match_here(p + 1, text, t + 1)
        } else {
            None
        }
    }

    fn find(&self, line: &str) -> Option<(usize, usize)> {
        let text: Vec<char> = line.chars().collect();
        let last = if self.anchored_start { 0 } else { text.len() };
        (0..last + 1).filter_map(|s| self.match_here(0, &text, s).map(|e| (s, e))).next()
    }
}

#[derive(Default)]
struct Opts {
    ignore_case: bool,
    invert: bool,
    line_numbers: bool,
    count: bool,
    only: bool,
}

fn search<R: BufRead>(re: &Regex, opts: &Opts, name: Option<&str>, input: R) -> io::Result<usize> {
    let mut hits = 0;
    for (i, line) in input.lines().enumerate() {
        let line = line?;
        let found = re.find(&line);
        if found.is_some() == opts.invert {
            continue;
        }
        hits += 1;
        if opts.count {
            continue;
        }
        let mut prefix = String::new();
        if let Some(n) = name {
            prefix.push_str(n);
            prefix.push(':');
        }
        if opts.line_numbers {
            prefix += &format!("{}:", i + 1);
        }
        match (opts.only, found) {
            (true, Some((s, e))) => {
                let m: String = line.chars().skip(s).take(e - s).collect();
                println!("{}{}", prefix, m);
            }
            _ => println!("{}{}", prefix, line),
        }
    }
    Ok(hits)
}

fn main() {
    let mut opts = Opts::default();
    let mut rest = Vec::new();
    for arg in env::args().skip(1) {
        if arg.len() > 1 && arg.starts_with('-') && rest.is_empty() {
            for f in arg[1..].chars() {
                match f {
                    'i' => opts.ignore_case = true,
                    'v' => opts.invert = true,
                    'n' => opts.line_numbers = true,
                    'c' => opts.count = true,
                    'o' => opts.only = true,
                    _ => {
                        eprintln!("grep: unknown flag -{}", f);
                        process::exit(2);
                    }
                }
            }
        } else {
            rest.push(arg);
        }
    }
    if rest.is_empty() {
        eprintln!("usage: grep [-ivnco] PATTERN [FILE...]");
        process::exit(2);
    }
    let pattern = rest.remove(0);

    // The test runs in an empty directory, so make the file it searches.
    fs::write("input.txt", "This is\nthe file's text\nThose ones\nnothing here\nthat was\n").unwrap();

    let re = match Regex::parse(&pattern, opts.ignore_case) {
        Ok(re) => re,
        Err(e) => {
            eprintln!("grep: {}", e);
            process::exit(2);
        }
    };
    let files = if rest.is_empty() { vec!["-".to_string()] } else { rest };
    let multi = files.len() > 1;
    let mut total = 0;
    for f in &files {
        let name = if multi { Some(f.as_str()) } else { None };
        let res = if f == "-" {
            search(&re, &opts, name, io::stdin().lock())
        } else {
            match fs::File::open(f) {
                Ok(file) => search(&re, &opts, name, io::BufReader::new(file)),
                Err(e) => {
                    eprintln!("grep: {}: {}", f, e);
                    continue;
                }
            }
        };
        match res {
            Ok(n) => {
                if opts.count {
                    println!("{}{}", name.map(|n| format!("{}:", n)).unwrap_or_default(), n);
                }
                total += n;
            }
            Err(e) => eprintln!("grep: {}: {}", f, e),
        }
    }

    // A few self-checks of the engine, printed so both compilers must agree.
    for (pat, text) in [("a*b", "aaab"), ("^$", ""), ("x[0-9]*y", "x123y!"), ("[^abc]", "abcd"), ("colou*r", "color"), ("\\.", "a.b")] {
        let re = Regex::parse(pat, false).unwrap();
        println!("{:>10} ~ {:<8} {:?}", pat, format!("{:?}", text), re.find(text));
    }
    println!("{:?}", Regex::parse("[abc", false).err());
    println!("{:?}", Regex::parse("*x", false).map(|r| r.pieces.len()));
    process::exit(if total > 0 { 0 } else { 1 });
}
