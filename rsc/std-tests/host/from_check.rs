// Host-only: G162's From impls (std/string.rs, option.rs) against alloc's
// and core's, by path: values and capacities. Built as std-tests/run.sh
// builds host/*.rs (rustc --extern stdlite=...).
use stdlite::option::Option as SOption;
use stdlite::string::String as SString;
use stdlite::vec::Vec as SVec;

fn sopt<T>(o: SOption<T>) -> Option<T> {
    match o {
        SOption::Some(x) => Some(x),
        SOption::None => None,
    }
}

fn main() {
    let mut n = 0;
    // From<char> for String: exactly len_utf8 of capacity (G144's part)
    for c in ['a', 'é', '€', '😀'] {
        let s: SString = From::from(c);
        let r: String = From::from(c);
        assert_eq!((s.as_str(), s.capacity()), (r.as_str(), r.capacity()));
        n += 1;
    }
    // From<&str>, From<&String>, From<&mut str> for String
    for t in ["", "a", "héllo", "🦀 x"] {
        let s: SString = From::from(t);
        let r: String = From::from(t);
        assert_eq!((s.as_str(), s.capacity()), (r.as_str(), r.capacity()));
        let s2: SString = From::from(&s);
        let r2: String = From::from(&r);
        assert_eq!((s2.as_str(), s2.capacity()), (r2.as_str(), r2.capacity()));
        let mut m = SString::from(t);
        let mut mr = String::from(t);
        let s3: SString = From::from(m.as_mut_str());
        let r3: String = From::from(mr.as_mut_str());
        assert_eq!((s3.as_str(), s3.capacity()), (r3.as_str(), r3.capacity()));
        // From<&str> for Vec<u8>: exactly s.len()
        let v: SVec<u8> = From::from(t);
        let w: Vec<u8> = From::from(t);
        assert_eq!((v.as_slice(), v.capacity()), (w.as_slice(), w.capacity()));
        n += 4;
    }
    // From<String> for Vec<u8>: the String's buffer (its capacity kept)
    for (t, cap) in [("", 0), ("ab", 10), ("héllo", 6)] {
        let mut s = SString::with_capacity(cap);
        s.push_str(t);
        let mut r = String::with_capacity(cap);
        r.push_str(t);
        let v: SVec<u8> = From::from(s);
        let w: Vec<u8> = From::from(r);
        assert_eq!((v.as_slice(), v.capacity()), (w.as_slice(), w.capacity()));
        n += 1;
    }
    // From<T> for Option<T>
    let a: SOption<i32> = From::from(4);
    let b: Option<i32> = From::from(4);
    assert_eq!(sopt(a), b);
    let c: SOption<SString> = From::from(SString::from("x"));
    assert_eq!(sopt(c).map(|s| s.as_str().to_string()), Some(String::from("x")));
    n += 2;
    println!("from_check: {} checks", n);
}
