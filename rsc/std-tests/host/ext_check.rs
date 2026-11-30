// Host-only: std-lite's SliceExt/StrExt/ToString against core's methods. Under
// rustc, method syntax reaches core's inherent methods first, so the
// programs beside this file can't reach these; this calls them by path
// over many inputs. Built and run by ../run.sh.
use stdlite::option::Option as SOption;
use stdlite::result::Result as SResult;
use stdlite::slice::{SliceCloneExt, SliceCopyExt, SliceEqExt, SliceExt, SliceOrdExt};
use stdlite::str::StrExt;
use stdlite::string::ToString as SToString;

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
        "abcabc", "ABCdef", "\u{200b}zero-width", "x\u{1680}", "Mixed Case 123 !?", "ZZ€aa🦀Q",
    ];
    let pats = ["", "a", "bc", "abc", "l", "llo", "€", "🦀", "crab", "zzz", " ", "é", "bcabc", "abcabc", "€uro€", "o€"];
    for s in strs {
        let s: &str = s;
        assert_eq!(StrExt::trim(s), s.trim(), "trim {:?}", s);
        assert_eq!(StrExt::trim_start(s), s.trim_start(), "trim_start {:?}", s);
        assert_eq!(StrExt::trim_end(s), s.trim_end(), "trim_end {:?}", s);
        assert_eq!(StrExt::to_ascii_uppercase(s).as_str(), s.to_ascii_uppercase(), "upper {:?}", s);
        assert_eq!(StrExt::to_ascii_lowercase(s).as_str(), s.to_ascii_lowercase(), "lower {:?}", s);
        // G65 is ASCII only: core's result wherever no other char has a case
        let caseless = s.chars().all(|c| c.is_ascii() || (c.to_lowercase().eq([c]) && c.to_uppercase().eq([c])));
        if caseless {
            let (u, l) = (StrExt::to_uppercase(s), StrExt::to_lowercase(s));
            assert_eq!((u.as_str(), u.capacity()), (s.to_uppercase().as_str(), s.to_uppercase().capacity()), "to_uppercase {:?}", s);
            assert_eq!((l.as_str(), l.capacity()), (s.to_lowercase().as_str(), s.to_lowercase().capacity()), "to_lowercase {:?}", s);
        }
        assert_eq!(StrExt::repeat(s, 3).as_str(), s.repeat(3));
        assert_eq!(StrExt::to_owned(s).as_str(), s);
        assert_eq!(SToString::to_string(s).as_str(), std::string::ToString::to_string(s));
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
            let r = match StrExt::rfind(s, p) {
                SOption::Some(i) => Some(i),
                SOption::None => None,
            };
            assert_eq!(r, s.rfind(p), "rfind {:?} {:?}", s, p);
            // &String and &&str, as rustc's Pattern takes them
            let o = stdlite::string::String::from(p);
            let (a, b) = (match StrExt::find(s, &o) { SOption::Some(i) => Some(i), SOption::None => None }, s.find(&String::from(p)));
            assert_eq!(a, b, "find &String {:?} {:?}", s, p);
            assert_eq!(StrExt::rfind(s, &&*p).is_some(), s.rfind(&p).is_some());
            assert_eq!(StrExt::starts_with(s, &o), s.starts_with(p));
            assert_eq!(StrExt::ends_with(s, &&*p), s.ends_with(&p));
        }
        // char patterns: every char of every test string, and some absent
        let mut cs: Vec<char> = strs.iter().flat_map(|t| t.chars()).collect();
        cs.extend(['q', '\0', '\u{10ffff}', 'é']);
        for c in cs {
            let f = match StrExt::find(s, c) { SOption::Some(i) => Some(i), SOption::None => None };
            assert_eq!(f, s.find(c), "find {:?} {:?}", s, c);
            let r = match StrExt::rfind(s, c) { SOption::Some(i) => Some(i), SOption::None => None };
            assert_eq!(r, s.rfind(c), "rfind {:?} {:?}", s, c);
            assert_eq!(StrExt::contains(s, c), s.contains(c), "contains {:?} {:?}", s, c);
            assert_eq!(StrExt::starts_with(s, c), s.starts_with(c), "starts_with {:?} {:?}", s, c);
            assert_eq!(StrExt::ends_with(s, c), s.ends_with(c), "ends_with {:?} {:?}", s, c);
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
        let v = SliceCloneExt::to_vec(s);
        assert_eq!(v.as_slice(), s);
        let mut f = base.clone();
        SliceCloneExt::fill(&mut f[..], 5);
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
    // SliceEqExt and SliceOrdExt: every small slice over a 3-letter
    // alphabet (duplicates included), against core
    let mut all: Vec<Vec<i32>> = vec![vec![]];
    for _ in 0..5 {
        let mut next = Vec::new();
        for v in &all {
            for x in 0..3 {
                let mut w = v.clone();
                w.push(x);
                next.push(w);
            }
        }
        all.extend(next.into_iter().filter(|w| w.len() <= 5));
        all.sort();
        all.dedup();
    }
    for v in &all {
        let s: &[i32] = v;
        for x in -1..4 {
            assert_eq!(SliceEqExt::contains(s, &x), s.contains(&x), "contains {:?} {}", s, x);
        }
        for w in all.iter().filter(|w| w.len() <= 3) {
            assert_eq!(SliceEqExt::starts_with(s, w), s.starts_with(w), "starts_with {:?} {:?}", s, w);
            assert_eq!(SliceEqExt::ends_with(s, w), s.ends_with(w), "ends_with {:?} {:?}", s, w);
        }
        let mut a = v.clone();
        let mut b = v.clone();
        SliceOrdExt::sort(&mut a[..]);
        b.sort();
        assert_eq!(a, b, "sort {:?}", v);
        for x in -1..4 {
            let r = match SliceOrdExt::binary_search(&b[..], &x) {
                SResult::Ok(i) => Ok(i),
                SResult::Err(i) => Err(i),
            };
            assert_eq!(r, b.binary_search(&x), "binary_search {:?} {}", b, x);
        }
    }
    // sort is stable: (key, tag) ordered by key only, against core's
    #[derive(Clone, Copy, Debug)]
    struct K(i32, i32);
    impl PartialEq for K {
        fn eq(&self, o: &K) -> bool {
            self.0 == o.0
        }
    }
    impl Eq for K {}
    impl PartialOrd for K {
        fn partial_cmp(&self, o: &K) -> Option<core::cmp::Ordering> {
            Some(self.0.cmp(&o.0))
        }
    }
    impl Ord for K {
        fn cmp(&self, o: &K) -> core::cmp::Ordering {
            self.0.cmp(&o.0)
        }
    }
    for v in all.iter().filter(|v| v.len() >= 2) {
        let ks: Vec<K> = v.iter().enumerate().map(|(i, &x)| K(x, i as i32)).collect();
        let mut a = ks.clone();
        let mut b = ks.clone();
        SliceOrdExt::sort(&mut a[..]);
        b.sort();
        let tags = |k: &[K]| k.iter().map(|k| (k.0, k.1)).collect::<Vec<_>>();
        assert_eq!(tags(&a), tags(&b), "stable sort {:?}", v);
    }
    // ToString: the blanket impl over Display, against alloc's
    struct P(i32, i32);
    impl core::fmt::Display for P {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            write!(f, "({}, {})", self.0, self.1)
        }
    }
    fn ts<T: core::fmt::Display + ?Sized>(x: &T) {
        assert_eq!(SToString::to_string(x).as_str(), std::string::ToString::to_string(x), "to_string");
    }
    for x in [0i64, 1, -1, 42, i64::MIN, i64::MAX] {
        ts(&x);
        ts(&(x as i8));
        ts(&(x as u8));
        ts(&(x as i16));
        ts(&(x as u16));
        ts(&(x as i32));
        ts(&(x as u32));
        ts(&(x as u64));
        ts(&(x as isize));
        ts(&(x as usize));
    }
    for x in [0.0f64, -0.0, 1.5, -2.25, 1e21, 1e-7, 0.1 + 0.2, f64::MAX, f64::INFINITY, f64::NAN] {
        ts(&x);
        ts(&(x as f32));
    }
    for c in ['a', '\'', '\n', 'é', '€', '🦀'] {
        ts(&c);
    }
    ts(&true);
    ts(&false);
    ts(&P(3, -4));
    ts(&stdlite::string::String::from("héllo"));
    ts("");
    // str::parse (StrExt::parse, FromStr in std-lite's num.rs) against
    // core's, for every integer type: the value, or the error's kind and
    // its Display
    let mut inputs: Vec<String> = [
        "", "+", "-", "0", "-0", "+0", "00", "007", " 1", "1 ", "1_0", "12a", "a12", "--1", "+-1", "-+1", "١",
        "99999999999999999999x", "x99999999999999999999", "-99999999999999999999", "340282366920938463463374607431768211456",
    ]
    .iter()
    .map(|x| String::from(*x))
    .collect();
    for v in [0i128, 1, 7, 9, 10, 99, 100, 127, 128, 255, 256, 32767, 32768, 65535, 65536, 2147483647, 2147483648, 4294967295, 4294967296] {
        for d in [-1i128, 0, 1] {
            for sign in ["", "+", "-"] {
                inputs.push(format!("{}{}", sign, v + d));
            }
        }
    }
    for v in [i64::MAX as i128, u64::MAX as i128] {
        for d in [-1i128, 0, 1] {
            inputs.push(format!("{}", v + d));
            inputs.push(format!("-{}", v + d));
        }
    }
    macro_rules! check_parse {
        ($($t:ty),*) => {$(
            for x in &inputs {
                let ours = match StrExt::parse::<$t>(x.as_str()) {
                    SResult::Ok(n) => Ok(n),
                    SResult::Err(e) => Err(format!("{:?} {}", e.kind(), e)),
                };
                let core = x.parse::<$t>().map_err(|e| format!("{:?} {}", e.kind(), e));
                assert_eq!(ours, core, "parse::<{}>({:?})", stringify!($t), x);
            }
        )*};
    }
    check_parse!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);
    // 3.7's slice methods by path against core: the split family over
    // every length and mid, and the pointers
    for len in 0..6usize {
        let base: Vec<i32> = (0..len as i32).map(|x| x * 3 - 4).collect();
        let a: &[i32] = &base;
        let f = |x: SOption<(&i32, &[i32])>| match x {
            SOption::Some((h, t)) => Some((*h, t.to_vec())),
            SOption::None => None,
        };
        assert_eq!(f(SliceExt::split_first(a)), a.split_first().map(|(h, t)| (*h, t.to_vec())));
        assert_eq!(f(SliceExt::split_last(a)), a.split_last().map(|(h, t)| (*h, t.to_vec())));
        let (mut m1, mut m2) = (base.clone(), base.clone());
        if let SOption::Some((h, t)) = SliceExt::split_first_mut(&mut m1[..]) {
            *h += 100;
            for x in t.iter_mut() {
                *x -= 1;
            }
        }
        if let Some((h, t)) = m2.split_first_mut() {
            *h += 100;
            for x in t.iter_mut() {
                *x -= 1;
            }
        }
        if let SOption::Some((l, t)) = SliceExt::split_last_mut(&mut m1[..]) {
            *l *= 7;
            if t.len() > 0 {
                t[0] = 9;
            }
        }
        if let Some((l, t)) = m2.split_last_mut() {
            *l *= 7;
            if t.len() > 0 {
                t[0] = 9;
            }
        }
        assert_eq!(m1, m2, "split_*_mut {}", len);
        for mid in 0..=len {
            let (mut m1, mut m2) = (base.clone(), base.clone());
            let (x1, y1) = SliceExt::split_at_mut(&mut m1[..], mid);
            let (x2, y2) = m2.split_at_mut(mid);
            assert_eq!((x1.to_vec(), y1.to_vec()), (x2.to_vec(), y2.to_vec()));
            for v in x1.iter_mut().chain(y1.iter_mut()) {
                *v += 1;
            }
            for v in x2.iter_mut().chain(y2.iter_mut()) {
                *v += 1;
            }
            assert_eq!(m1, m2);
        }
        assert_eq!(SliceExt::as_ptr(a), a.as_ptr());
        let (r1, r2) = (SliceExt::as_ptr_range(a), a.as_ptr_range());
        assert_eq!((r1.start, r1.end), (r2.start, r2.end));
        let mut m = base.clone();
        let p1 = SliceExt::as_mut_ptr(&mut m[..]);
        assert_eq!(p1, m.as_mut_ptr());
    }
    let zst = [(), (), ()];
    let (r1, r2) = (SliceExt::as_ptr_range(&zst[..]), zst.as_ptr_range());
    assert_eq!((r1.start, r1.end), (r2.start, r2.end));
    let d: &[u8] = stdlite::default::Default::default();
    let dm: &mut [u8] = stdlite::default::Default::default();
    assert_eq!((d.len(), dm.len()), (0, 0));
    let mut w = [1, 2, 3];
    let mut rest: &mut [i32] = &mut w;
    let head = stdlite::mem::take(&mut rest);
    head[1] = 20;
    assert_eq!((rest.len(), w), (0, [1, 20, 3]));
    // 3.7's std::ptr and std::char against core's
    use stdlite::ptr::PtrExt;
    let x = 3u64;
    let (pn, pm): (*const u64, *mut u64) = (stdlite::ptr::null(), stdlite::ptr::null_mut());
    assert_eq!((pn, pm), (core::ptr::null(), core::ptr::null_mut()));
    assert_eq!((PtrExt::is_null(pn), PtrExt::is_null(pm)), (true, true));
    assert_eq!(PtrExt::is_null(&x as *const u64), false);
    let arr = [5u32, 6, 7, 8];
    let p = arr.as_ptr();
    unsafe {
        assert_eq!((PtrExt::add(p, 3), PtrExt::offset(PtrExt::add(p, 3), -2), PtrExt::sub(PtrExt::add(p, 3), 3)), (p.add(3), p.add(3).offset(-2), p.add(3).sub(3)));
        let mut m = [0u8; 4];
        let pm = m.as_mut_ptr();
        assert_eq!((PtrExt::add(pm, 2), PtrExt::offset(pm, 1), PtrExt::sub(PtrExt::add(pm, 4), 1)), (pm.add(2), pm.offset(1), pm.add(4).sub(1)));
    }
    let mut y = 4u8;
    assert_eq!(PtrExt::is_null(&mut y as *mut u8), false);
    let mut i: u32 = 0;
    loop {
        let a = match stdlite::char::from_u32(i) {
            SOption::Some(c) => Some(c),
            SOption::None => None,
        };
        assert_eq!(a, core::char::from_u32(i), "from_u32 {:x}", i);
        if let Some(c) = a {
            assert_eq!(unsafe { stdlite::char::from_u32_unchecked(i) }, c);
        }
        if i >= 0xFFFF_FFF0 {
            break;
        }
        // every value near the edges, every 251st elsewhere
        i = if i < 0x11_0100 && (i < 0x100 || (i > 0xD700 && i < 0xE100) || i > 0x10_FF00) { i + 1 } else { i.saturating_add(251) };
    }
    for radix in 2..=36u32 {
        for num in 0..40u32 {
            let a = match stdlite::char::from_digit(num, radix) {
                SOption::Some(c) => Some(c),
                SOption::None => None,
            };
            assert_eq!(a, core::char::from_digit(num, radix));
        }
    }
    // G61: to_vec and fill on a Clone (not Copy) type: each clone and drop
    // in core's order, and to_vec's capacity
    for n in 0..5usize {
        let la = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let lb = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut a: Vec<Logged> = (0..n as u32).map(|i| Logged(i, la.clone())).collect();
        let mut b: Vec<Logged> = (0..n as u32).map(|i| Logged(i, lb.clone())).collect();
        SliceCloneExt::fill(&mut a[..], Logged(50, la.clone()));
        b.fill(Logged(50, lb.clone()));
        assert_eq!(*la.borrow(), *lb.borrow(), "fill {}", n);
        let va = SliceCloneExt::to_vec(&a[..]);
        let vb = b.to_vec();
        assert_eq!((va.len(), va.capacity()), (vb.len(), vb.capacity()));
        drop(va);
        drop(vb);
        assert_eq!(*la.borrow(), *lb.borrow(), "to_vec {}", n);
        let sa = SliceCloneExt::to_vec(&[String::from("x"), String::from("yz")][..]);
        assert_eq!(sa.as_slice(), [String::from("x"), String::from("yz")]);
    }
    println!("ext_check ok");
    // vec::__from_array (G3a's by-value array IntoIterator): the items
    // moved, each dropped once, by the Vec
    let a = [String::from("x"), String::from("yy"), String::from("zzz")];
    let v = unsafe { stdlite::vec::__from_array(a.as_ptr(), 3) };
    std::mem::forget(a);
    assert_eq!((v.len(), v.capacity()), (3, 3));
    assert_eq!((v[0].as_str(), v[1].as_str(), v[2].as_str()), ("x", "yy", "zzz"));
    drop(v);
    let e: [u8; 0] = [];
    let v = unsafe { stdlite::vec::__from_array(e.as_ptr(), 0) };
    assert_eq!((v.len(), v.capacity()), (0, 0));
    let z = [(), (), ()];
    let v = unsafe { stdlite::vec::__from_array(z.as_ptr(), 3) };
    assert_eq!(v.len(), 3);
    let drops = std::rc::Rc::new(std::cell::Cell::new(0));
    struct Dr(std::rc::Rc<std::cell::Cell<u32>>);
    impl Drop for Dr {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }
    let d = [Dr(drops.clone()), Dr(drops.clone())];
    let v = unsafe { stdlite::vec::__from_array(d.as_ptr(), 2) };
    std::mem::forget(d);
    assert_eq!(drops.get(), 0);
    drop(v);
    assert_eq!(drops.get(), 2);

}

/// Logs each clone (+100) and drop.
struct Logged(u32, std::rc::Rc<std::cell::RefCell<Vec<u32>>>);
impl Clone for Logged {
    fn clone(&self) -> Logged {
        self.1.borrow_mut().push(self.0 + 100);
        Logged(self.0, self.1.clone())
    }
}
impl Drop for Logged {
    fn drop(&mut self) {
        self.1.borrow_mut().push(self.0);
    }
}
