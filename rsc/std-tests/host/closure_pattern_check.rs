// Host-only: G25's closure and fn item patterns (std/str.rs's
// `impl<F: FnMut(char) -> bool> Pattern for F`) against core's, by path:
// each method's result and every call of the closure (the char it got, in
// order). The iterators are drained from the front, the back and mixed
// schedules. Built and run by ../run.sh.
use std::cell::RefCell;
use stdlite::iter::{DoubleEndedIterator as SDe, Iterator as SIter};
use stdlite::option::Option as SOption;
use stdlite::str::StrExt;

fn o<T>(x: SOption<T>) -> Option<T> {
    match x {
        SOption::Some(v) => Some(v),
        SOption::None => None,
    }
}

/// Bit k of `sched` (mod 16) picks next_back for the k-th call.
fn drain_s<I: SDe>(mut it: I, sched: u32) -> Vec<I::Item> {
    let mut v = Vec::new();
    let mut k = 0;
    loop {
        let x = if (sched >> (k % 16)) & 1 == 1 { it.next_back() } else { it.next() };
        match o(x) {
            Some(x) => v.push(x),
            None => return v,
        }
        k += 1;
    }
}

fn drain_c<I: DoubleEndedIterator>(mut it: I, sched: u32) -> Vec<I::Item> {
    let mut v = Vec::new();
    let mut k = 0;
    loop {
        let x = if (sched >> (k % 16)) & 1 == 1 { it.next_back() } else { it.next() };
        match x {
            Some(x) => v.push(x),
            None => return v,
        }
        k += 1;
    }
}

fn fwd_s<I: SIter>(mut it: I) -> Vec<I::Item> {
    let mut v = Vec::new();
    while let SOption::Some(x) = it.next() {
        v.push(x);
    }
    v
}

const SCHEDS: [u32; 5] = [0, 0xffff, 0x5555, 0xaaaa, 0x3333];

fn is_a(c: char) -> bool {
    c == 'a'
}

fn main() {
    let strs = [
        "", " ", "a", "aa", "  hello  ", "\t\n x \r\n", "héllo wörld", "\u{a0}\u{3000}mid\u{2029}", "€uro€", "🦀crab🦀",
        "abcabc", "a,b,,c,", ",", "1,22;333", "  a  b\t c\n", "aXbXXc", "9to5", "ab ba",
    ];
    let preds: [fn(char) -> bool; 6] = [char::is_whitespace, char::is_numeric, is_a, |c| c == ',' || c == ';', char::is_uppercase, |c| c > 'z'];
    let mut n = 0;
    for s in strs {
        for (pi, p) in preds.iter().enumerate() {
            let p = *p;
            // the fn item itself (no log), then a logging closure each
            assert_eq!(o(StrExt::find(s, p)), s.find(p), "find {:?} {}", s, pi);
            let la = RefCell::new(Vec::new());
            let lb = RefCell::new(Vec::new());
            let fa = |c: char| {
                la.borrow_mut().push(c);
                p(c)
            };
            let fb = |c: char| {
                lb.borrow_mut().push(c);
                p(c)
            };
            macro_rules! same {
                ($name:expr, $a:expr, $b:expr) => {{
                    la.borrow_mut().clear();
                    lb.borrow_mut().clear();
                    let a = $a;
                    let b = $b;
                    assert_eq!((a, &*la.borrow()), (b, &*lb.borrow()), "{} {:?} pred {}", $name, s, pi);
                    n += 1;
                }};
            }
            same!("starts_with", StrExt::starts_with(s, fa), s.starts_with(fb));
            same!("ends_with", StrExt::ends_with(s, fa), s.ends_with(fb));
            same!("find", o(StrExt::find(s, fa)), s.find(fb));
            same!("rfind", o(StrExt::rfind(s, fa)), s.rfind(fb));
            same!("contains", StrExt::contains(s, fa), s.contains(fb));
            same!("strip_prefix", o(StrExt::strip_prefix(s, fa)), s.strip_prefix(fb));
            same!("strip_suffix", o(StrExt::strip_suffix(s, fa)), s.strip_suffix(fb));
            same!("split_once", o(StrExt::split_once(s, fa)), s.split_once(fb));
            same!("trim_matches", StrExt::trim_matches(s, fa), s.trim_matches(fb));
            same!("trim_start_matches", StrExt::trim_start_matches(s, fa), s.trim_start_matches(fb));
            same!("trim_end_matches", StrExt::trim_end_matches(s, fa), s.trim_end_matches(fb));
            same!("replace", StrExt::replace(s, fa, "<>").as_str().to_string(), s.replace(fb, "<>"));
            for k in 0..4 {
                same!("splitn", fwd_s(StrExt::splitn(s, k, fa)), s.splitn(k, fb).collect::<Vec<_>>());
            }
            for sched in SCHEDS {
                same!("split", drain_s(StrExt::split(s, fa), sched), drain_c(s.split(fb), sched));
                same!("rsplit", drain_s(StrExt::rsplit(s, fa), sched), drain_c(s.rsplit(fb), sched));
                same!("split_inclusive", drain_s(StrExt::split_inclusive(s, fa), sched), drain_c(s.split_inclusive(fb), sched));
                same!("matches", drain_s(StrExt::matches(s, fa), sched), drain_c(s.matches(fb), sched));
            }
        }
    }
    // a closure that changes state between calls (FnMut)
    for s in strs {
        let mut k = 0;
        let a = StrExt::trim_start_matches(s, |_: char| {
            k += 1;
            k < 3
        });
        let mut k = 0;
        let b = s.trim_start_matches(|_: char| {
            k += 1;
            k < 3
        });
        assert_eq!(a, b);
        n += 1;
    }
    println!("closure_pattern_check: {} cases", n);
}
