// Host-only: std-lite's SliceExt/StrExt against core's methods. Under
// rustc, method syntax reaches core's inherent methods first, so the
// programs beside this file can't reach these; this calls them by path
// over many inputs. Built and run by ../run.sh.
use stdlite::option::Option as SOption;
use stdlite::slice::{SliceCopyExt, SliceExt};
use stdlite::str::StrExt;

fn opt<T: Copy + PartialEq + std::fmt::Debug>(a: SOption<&T>, b: Option<&T>, what: &str) {
    let a = match a {
        SOption::Some(x) => Some(*x),
        SOption::None => None,
    };
    assert_eq!(a, b.copied(), "{}", what);
}

fn main() {
    let strs = [
        "", " ", "a", "  hello  ", "\t\n x \r\n", "héllo wörld", "\u{a0}\u{3000}mid\u{2029}\u{85}", "€uro€", "🦀crab🦀",
        "abcabc", "ABCdef", "\u{200b}zero-width", "x\u{1680}",
    ];
    let pats = ["", "a", "bc", "abc", "l", "llo", "€", "🦀", "crab", "zzz", " ", "é"];
    for s in strs {
        let s: &str = s;
        assert_eq!(StrExt::trim(s), s.trim(), "trim {:?}", s);
        assert_eq!(StrExt::trim_start(s), s.trim_start(), "trim_start {:?}", s);
        assert_eq!(StrExt::trim_end(s), s.trim_end(), "trim_end {:?}", s);
        assert_eq!(StrExt::to_ascii_uppercase(s).as_str(), s.to_ascii_uppercase(), "upper {:?}", s);
        assert_eq!(StrExt::to_ascii_lowercase(s).as_str(), s.to_ascii_lowercase(), "lower {:?}", s);
        assert_eq!(StrExt::repeat(s, 3).as_str(), s.repeat(3));
        assert_eq!(StrExt::to_owned(s).as_str(), s);
        assert_eq!(StrExt::to_string(s).as_str(), s);
        for i in 0..s.len() + 2 {
            assert_eq!(StrExt::is_char_boundary(s, i), s.is_char_boundary(i), "boundary {:?} {}", s, i);
        }
        for p in pats {
            let f = match StrExt::find(s, p) {
                SOption::Some(i) => Some(i),
                SOption::None => None,
            };
            assert_eq!(f, s.find(p), "find {:?} {:?}", s, p);
            assert_eq!(StrExt::contains(s, p), s.contains(p));
            assert_eq!(StrExt::starts_with(s, p), s.starts_with(p));
            assert_eq!(StrExt::ends_with(s, p), s.ends_with(p));
        }
        for t in strs {
            assert_eq!(StrExt::eq_ignore_ascii_case(s, t), s.eq_ignore_ascii_case(t));
        }
        let mut u = stdlite::string::String::from(s);
        let mut v = String::from(s);
        loop {
            let a = match u.pop() {
                SOption::Some(c) => Some(c),
                SOption::None => None,
            };
            assert_eq!(a, v.pop());
            assert_eq!(u.as_str(), v.as_str());
            if a.is_none() {
                break;
            }
        }
    }
    for n in 0..6usize {
        let base: Vec<i32> = (0..n as i32).map(|x| x * 3 - 2).collect();
        let s: &[i32] = &base;
        opt(SliceExt::first(s), s.first(), "first");
        opt(SliceExt::last(s), s.last(), "last");
        for i in 0..n + 2 {
            opt(SliceExt::get(s, i), s.get(i), "get");
        }
        for mid in 0..n + 1 {
            let (a, b) = SliceExt::split_at(s, mid);
            assert_eq!((a, b), s.split_at(mid));
        }
        let mut r1 = base.clone();
        let mut r2 = base.clone();
        SliceExt::reverse(&mut r1[..]);
        r2.reverse();
        assert_eq!(r1, r2);
        for a in 0..n {
            for b in 0..n {
                let mut x = base.clone();
                let mut y = base.clone();
                SliceExt::swap(&mut x[..], a, b);
                y.swap(a, b);
                assert_eq!(x, y);
            }
        }
        if let SOption::Some(x) = SliceExt::last_mut(&mut r1[..]) {
            *x = 99;
        }
        if let SOption::Some(x) = SliceExt::first_mut(&mut r1[..]) {
            *x += 1;
        }
        if let SOption::Some(x) = SliceExt::get_mut(&mut r1[..], 1) {
            *x = 7;
        }
        if let Some(x) = r2.last_mut() {
            *x = 99;
        }
        if let Some(x) = r2.first_mut() {
            *x += 1;
        }
        if let Some(x) = r2.get_mut(1) {
            *x = 7;
        }
        assert_eq!(r1, r2);
        let v = SliceCopyExt::to_vec(s);
        assert_eq!(v.as_slice(), s);
        let mut f = base.clone();
        SliceCopyExt::fill(&mut f[..], 5);
        assert!(f.iter().all(|&x| x == 5));
        let mut c = vec![0; n];
        SliceCopyExt::copy_from_slice(&mut c[..], s);
        assert_eq!(c, base);
    }
    // strings with non-ASCII whitespace, against char::is_whitespace
    for c in 0..0x3100u32 {
        if let Some(ch) = char::from_u32(c) {
            assert_eq!(stdlite::str::is_whitespace(c), ch.is_whitespace(), "{:x}", c);
        }
    }
    println!("ext_check ok");
}
