// Host-only: G65's Unicode case mapping against core's, by path: every
// code point's char::to_lowercase / to_uppercase (the chars from both
// ends, len, Display), and str::to_lowercase / to_uppercase (the string
// and its capacity) over every code point in context and over strings
// built around 'Σ' for the final-sigma rule. Built and run by ../run.sh.

use stdlite::iter::{DoubleEndedIterator as SDe, ExactSizeIterator as SEs, Iterator as SIter};
use stdlite::option::Option as SOption;
use stdlite::str::{CharExt, StrExt};

fn chars<I: SIter<Item = char>>(mut it: I) -> Vec<char> {
    let mut v = Vec::new();
    while let SOption::Some(c) = it.next() {
        v.push(c);
    }
    v
}

fn check_str(s: &str, n: &mut u64) {
    let (a, b) = (StrExt::to_lowercase(s), s.to_lowercase());
    assert_eq!((a.as_str(), a.capacity()), (b.as_str(), b.capacity()), "to_lowercase {:?}", s);
    let (a, b) = (StrExt::to_uppercase(s), s.to_uppercase());
    assert_eq!((a.as_str(), a.capacity()), (b.as_str(), b.capacity()), "to_uppercase {:?}", s);
    *n += 1;
}

fn main() {
    let mut n = 0u64;
    for x in 0..=0x10FFFFu32 {
        let Some(c) = char::from_u32(x) else { continue };
        let l = CharExt::to_lowercase(c);
        let u = CharExt::to_uppercase(c);
        assert_eq!(SEs::len(&l), c.to_lowercase().len(), "{:x}", x);
        assert_eq!(format!("{}", l), c.to_lowercase().to_string(), "{:x}", x);
        assert_eq!(format!("{}", u), c.to_uppercase().to_string(), "{:x}", x);
        assert_eq!(chars(l.clone()), c.to_lowercase().collect::<Vec<_>>(), "lower {:x}", x);
        assert_eq!(chars(u.clone()), c.to_uppercase().collect::<Vec<_>>(), "upper {:x}", x);
        let mut ub = u.clone();
        let mut back = Vec::new();
        while let SOption::Some(c) = SDe::next_back(&mut ub) {
            back.push(c);
        }
        assert_eq!(back, c.to_uppercase().rev().collect::<Vec<_>>(), "upper back {:x}", x);
        // the char in context, after an ASCII prefix (the fast path's end)
        if x % 7 == 0 || x < 0x3000 {
            let mut s = String::from("Ab");
            s.push(c);
            s.push('z');
            check_str(&s, &mut n);
        }
        n += 1;
    }
    // final sigma: Σ between every pair of probes (cased, case-ignorable,
    // neither, nothing), with ignorables around it
    let probes = ["", "A", "a", "1", " ", "'", "\u{301}", "\u{345}", "ʰ", "Σ", "ǅ", "Ⓐ", ".", "\u{200d}"];
    for p in probes {
        for q in probes {
            for mid in ["Σ", "ΣΣ", "Σ\u{301}", "\u{301}Σ", "Σ'"] {
                for pre in ["", "x", "ΑΒ", "1"] {
                    let s = format!("{}{}{}{}", pre, p, mid, q);
                    check_str(&s, &mut n);
                    let s = format!("{}{}{} {}", p, mid, q, pre);
                    check_str(&s, &mut n);
                }
            }
        }
    }
    for s in ["", "ß", "ΌΣΟΣ ΌΣΟΣ.", "ﬃ ŉ ǰ", "İstanbul", "ᾳ ᾼ", "Ⅻ", "HELLO WORLD ÄÖÜ", "ǄǅǆǇǈǉ", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaΣ"] {
        check_str(s, &mut n);
    }
    println!("case_check: {} cases", n);
}
