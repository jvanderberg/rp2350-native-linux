// Host-only: 3.7's str methods (std/str.rs's StrExt: chars, char_indices,
// bytes, lines, split_whitespace, split, rsplit, splitn, split_once,
// strip_prefix, strip_suffix, trim_matches, replace; str::from_utf8 and
// Utf8Error; String::from_utf8 and retain) against core's and alloc's, by
// path. The iterators are drained from the front, the back and mixed
// schedules. Built and run by ../run.sh.

use stdlite::iter::{DoubleEndedIterator as SDe, Iterator as SIter};
use stdlite::option::Option as SOption;
use stdlite::result::Result as SResult;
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

const SCHEDS: [u32; 6] = [0, 0xffff, 0x5555, 0xaaaa, 0x3333, 0x0f0f];

fn main() {
    let strs = [
        "", " ", "a", "  hello  ", "\t\n x \r\n", "héllo wörld", "\u{a0}\u{3000}mid\u{2029}\u{85}", "€uro€", "🦀crab🦀",
        "abcabc", "ABCdef", "a\nb", "a\r\nb\r\n", "\n", "\r\n", "a\r", "\n\n", "x\ry\n", "line\nlast", "  a  b\t c\n",
        "a,b,,c,", ",", ",,", "aaa", "aaaa", "é,é", "x\u{1680}y",
    ];
    let pats = ["", "a", "aa", "bc", "abc", ",", ",,", "l", "llo", "€", "🦀", "crab", "zzz", " ", "é", "\n", "\r\n"];
    let chars = ['a', ',', ' ', 'é', '€', '🦀', '\n', 'z', 'l', 'c'];
    let mut n = 0;
    for s in strs {
        let s: &str = s;
        for sched in SCHEDS {
            assert_eq!(drain_s(StrExt::chars(s), sched), drain_c(s.chars(), sched), "chars {:?} {:x}", s, sched);
            assert_eq!(drain_s(StrExt::char_indices(s), sched), drain_c(s.char_indices(), sched), "char_indices {:?}", s);
            assert_eq!(drain_s(StrExt::bytes(s), sched), drain_c(s.bytes(), sched), "bytes {:?}", s);
            assert_eq!(drain_s(StrExt::lines(s), sched), drain_c(s.lines(), sched), "lines {:?} {:x}", s, sched);
            assert_eq!(drain_s(StrExt::split_whitespace(s), sched), drain_c(s.split_whitespace(), sched), "split_whitespace {:?}", s);
            n += 5;
        }
        let (lo, hi) = SIter::size_hint(&StrExt::chars(s));
        assert_eq!((lo, o(hi)), s.chars().size_hint());
        let mut c = StrExt::chars(s);
        c.next();
        let mut d = s.chars();
        d.next();
        assert_eq!(c.as_str(), d.as_str());
        let mut ci = StrExt::char_indices(s);
        ci.next_back();
        let mut di = s.char_indices();
        di.next_back();
        assert_eq!(ci.as_str(), di.as_str());
        for p in pats {
            let p: &str = p;
            assert_eq!(fwd_s(StrExt::split(s, p)), s.split(p).collect::<Vec<_>>(), "split {:?} {:?}", s, p);
            assert_eq!(fwd_s(StrExt::rsplit(s, p)), s.rsplit(p).collect::<Vec<_>>(), "rsplit {:?} {:?}", s, p);
            assert_eq!(fwd_s(StrExt::split_inclusive(s, p)), s.split_inclusive(p).collect::<Vec<_>>(), "split_inclusive {:?} {:?}", s, p);
            assert_eq!(fwd_s(StrExt::matches(s, p)), s.matches(p).collect::<Vec<_>>(), "matches {:?} {:?}", s, p);
            for k in 0..4 {
                assert_eq!(fwd_s(StrExt::splitn(s, k, p)), s.splitn(k, p).collect::<Vec<_>>(), "splitn {:?} {} {:?}", s, k, p);
            }
            assert_eq!(o(StrExt::split_once(s, p)), s.split_once(p), "split_once {:?} {:?}", s, p);
            assert_eq!(o(StrExt::strip_prefix(s, p)), s.strip_prefix(p));
            assert_eq!(o(StrExt::strip_suffix(s, p)), s.strip_suffix(p));
            for to in ["", "XY", "-"] {
                let a = StrExt::replace(s, p, to);
                let b = s.replace(p, to);
                assert_eq!((a.as_str(), a.capacity()), (b.as_str(), b.capacity()), "replace {:?} {:?} {:?}", s, p, to);
            }
            // &String and &&str, as rustc's Pattern takes them
            let ps = stdlite::string::String::from(p);
            assert_eq!(fwd_s(StrExt::split(s, &ps)), s.split(p).collect::<Vec<_>>());
            assert_eq!(o(StrExt::split_once(s, &&*p)), s.split_once(&p));
            n += 14;
        }
        for c in chars {
            for sched in SCHEDS {
                assert_eq!(drain_s(StrExt::split(s, c), sched), drain_c(s.split(c), sched), "split {:?} {:?} {:x}", s, c, sched);
                assert_eq!(drain_s(StrExt::rsplit(s, c), sched), drain_c(s.rsplit(c), sched), "rsplit {:?} {:?} {:x}", s, c, sched);
                assert_eq!(drain_s(StrExt::split_inclusive(s, c), sched), drain_c(s.split_inclusive(c), sched), "split_inclusive {:?} {:?} {:x}", s, c, sched);
                assert_eq!(drain_s(StrExt::matches(s, c), sched), drain_c(s.matches(c), sched), "matches {:?} {:?} {:x}", s, c, sched);
                n += 4;
            }
            for k in 0..4 {
                assert_eq!(fwd_s(StrExt::splitn(s, k, c)), s.splitn(k, c).collect::<Vec<_>>(), "splitn {:?} {} {:?}", s, k, c);
            }
            assert_eq!(o(StrExt::split_once(s, c)), s.split_once(c));
            assert_eq!(o(StrExt::strip_prefix(s, c)), s.strip_prefix(c));
            assert_eq!(o(StrExt::strip_suffix(s, c)), s.strip_suffix(c));
            assert_eq!(StrExt::trim_matches(s, c), s.trim_matches(c), "trim_matches {:?} {:?}", s, c);
            for to in ["", "-", "--", "€€"] {
                let a = StrExt::replace(s, c, to);
                let b = s.replace(c, to);
                assert_eq!((a.as_str(), a.capacity()), (b.as_str(), b.capacity()), "replace {:?} {:?} {:?}", s, c, to);
            }
            n += 8;
        }
        // G55: escape_default, as chars (with size_hint), Display and to_string's capacity
        {
            let mut a = StrExt::escape_default(s);
            let mut b = s.escape_default();
            loop {
                let (lo, hi) = SIter::size_hint(&a);
                assert_eq!((lo, o(hi)), b.size_hint(), "escape size_hint {:?}", s);
                let (x, y) = (o(a.next()), b.next());
                assert_eq!(x, y, "escape_default {:?}", s);
                if x.is_none() {
                    break;
                }
            }
            let a = stdlite::string::ToString::to_string(&StrExt::escape_default(s));
            let b = s.escape_default().to_string();
            assert_eq!((a.as_str(), a.capacity()), (b.as_str(), b.capacity()));
            assert_eq!(format!("[{}]", StrExt::escape_default(s)), format!("[{}]", s.escape_default()));
            n += 3;
        }
        // retain, by a few predicates (each char once, in order)
        for k in 0..4u32 {
            let keep = |c: char| match k {
                0 => c.is_alphabetic(),
                1 => !c.is_whitespace(),
                2 => (c as u32) % 2 == 0,
                _ => false,
            };
            let mut a = stdlite::string::String::from(s);
            let mut la = Vec::new();
            a.retain(|c| {
                la.push(c);
                keep(c)
            });
            let mut b = String::from(s);
            let mut lb = Vec::new();
            b.retain(|c| {
                lb.push(c);
                keep(c)
            });
            assert_eq!((a.as_str(), la), (b.as_str(), lb), "retain {:?} {}", s, k);
            n += 1;
        }
    }
    // from_utf8: every 1- and 2-byte string, and random ones to 6 bytes
    // biased to the UTF-8 lead and continuation bytes
    let mut inputs: Vec<Vec<u8>> = Vec::new();
    for a in 0..=255u8 {
        inputs.push(vec![a]);
        for b in 0..=255u8 {
            inputs.push(vec![a, b]);
        }
    }
    let mut r: u64 = 1;
    let pick = [0x00u8, 0x41, 0x7f, 0x80, 0x8f, 0x90, 0x9f, 0xa0, 0xbf, 0xc0, 0xc1, 0xc2, 0xdf, 0xe0, 0xe1, 0xec, 0xed, 0xee, 0xef, 0xf0, 0xf1, 0xf3, 0xf4, 0xf5, 0xff];
    for _ in 0..200_000 {
        r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let len = (r >> 60) as usize % 7;
        let mut v = Vec::new();
        let mut x = r;
        for _ in 0..len {
            v.push(pick[(x % pick.len() as u64) as usize]);
            x /= pick.len() as u64;
        }
        inputs.push(v);
    }
    for v in &inputs {
        let a = match stdlite::str::from_utf8(v) {
            SResult::Ok(s) => Ok(s),
            SResult::Err(e) => Err((e.valid_up_to(), o(e.error_len()), format!("{}", e), format!("{:?}", e))),
        };
        let b = match std::str::from_utf8(v) {
            Ok(s) => Ok(s),
            Err(e) => Err((e.valid_up_to(), e.error_len(), format!("{}", e), format!("{:?}", e))),
        };
        assert_eq!(a, b, "from_utf8 {:?}", v);
        let mut sv = stdlite::vec::Vec::new();
        for x in v {
            sv.push(*x);
        }
        let a = match stdlite::string::String::from_utf8(sv) {
            SResult::Ok(s) => Ok(std::string::String::from(s.as_str())),
            SResult::Err(e) => Err((format!("{}", e), format!("{:?}", e), e.as_bytes().to_vec(), e.into_bytes().as_slice().to_vec())),
        };
        let b = match String::from_utf8(v.clone()) {
            Ok(s) => Ok(s),
            Err(e) => Err((format!("{}", e), format!("{:?}", e), e.as_bytes().to_vec(), e.into_bytes())),
        };
        assert_eq!(a, b, "String::from_utf8 {:?}", v);
        let a = stdlite::string::String::from_utf8_lossy(v).into_owned();
        let b = String::from_utf8_lossy(v).into_owned();
        assert_eq!((a.as_str(), a.capacity()), (b.as_str(), b.capacity()), "from_utf8_lossy {:?}", v);
        n += 3;
    }
    // G41: CharExt::from_u32 against core's, near every edge and sparsely elsewhere
    let mut i: u32 = 0;
    loop {
        assert_eq!(o(<char as stdlite::str::CharExt>::from_u32(i)), char::from_u32(i), "from_u32 {:x}", i);
        n += 1;
        if i >= 0xFFFF_FF00 {
            break;
        }
        i = if i < 0x100 || (i > 0xD7F0 && i < 0xE010) || (i > 0x10_FFF0 && i < 0x11_0010) { i + 1 } else { i.saturating_add(997) };
    }
    println!("str_check: {} cases", n);
}
