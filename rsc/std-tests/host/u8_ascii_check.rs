// Host-only: std-lite's U8Ext (G37) against core's u8 methods, by path,
// for every byte (and every pair for eq_ignore_ascii_case); SliceAsciiExt
// against core's [u8] methods over every 1- and 2-byte string and longer
// ones. Built and run by ../run.sh.
use stdlite::str::{SliceAsciiExt, U8Ext};

/// The [u8] forms of `s` (and `t` for eq_ignore_ascii_case), against core's.
fn slice_forms(s: &[u8], t: &[u8]) {
    assert_eq!(SliceAsciiExt::is_ascii(s), s.is_ascii(), "{:?}", s);
    assert_eq!(SliceAsciiExt::eq_ignore_ascii_case(s, t), s.eq_ignore_ascii_case(t), "{:?} {:?}", s, t);
    let (a, b) = (SliceAsciiExt::to_ascii_uppercase(s), s.to_ascii_uppercase());
    assert_eq!((a.as_slice(), a.capacity()), (&b[..], b.capacity()), "upper {:?}", s);
    let (a, b) = (SliceAsciiExt::to_ascii_lowercase(s), s.to_ascii_lowercase());
    assert_eq!((a.as_slice(), a.capacity()), (&b[..], b.capacity()), "lower {:?}", s);
    let (mut x, mut y) = (s.to_vec(), s.to_vec());
    SliceAsciiExt::make_ascii_uppercase(&mut x[..]);
    y.make_ascii_uppercase();
    assert_eq!(x, y, "make upper {:?}", s);
    SliceAsciiExt::make_ascii_lowercase(&mut x[..]);
    y.make_ascii_lowercase();
    assert_eq!(x, y, "make lower {:?}", s);
}

fn main() {
    let mut n = 0;
    for b in 0..=255u8 {
        let a = [
            U8Ext::is_ascii(&b), U8Ext::is_ascii_alphabetic(&b), U8Ext::is_ascii_uppercase(&b), U8Ext::is_ascii_lowercase(&b),
            U8Ext::is_ascii_alphanumeric(&b), U8Ext::is_ascii_digit(&b), U8Ext::is_ascii_hexdigit(&b),
            U8Ext::is_ascii_punctuation(&b), U8Ext::is_ascii_graphic(&b), U8Ext::is_ascii_whitespace(&b),
            U8Ext::is_ascii_control(&b),
        ];
        let c = [
            b.is_ascii(), b.is_ascii_alphabetic(), b.is_ascii_uppercase(), b.is_ascii_lowercase(), b.is_ascii_alphanumeric(),
            b.is_ascii_digit(), b.is_ascii_hexdigit(), b.is_ascii_punctuation(), b.is_ascii_graphic(), b.is_ascii_whitespace(),
            b.is_ascii_control(),
        ];
        assert_eq!(a, c, "byte {}", b);
        assert_eq!((U8Ext::to_ascii_uppercase(&b), U8Ext::to_ascii_lowercase(&b)), (b.to_ascii_uppercase(), b.to_ascii_lowercase()));
        let (mut x, mut y) = (b, b);
        U8Ext::make_ascii_uppercase(&mut x);
        y.make_ascii_uppercase();
        assert_eq!(x, y);
        U8Ext::make_ascii_lowercase(&mut x);
        y.make_ascii_lowercase();
        assert_eq!(x, y);
        for o in 0..=255u8 {
            assert_eq!(U8Ext::eq_ignore_ascii_case(&b, &o), b.eq_ignore_ascii_case(&o));
            slice_forms(&[b, o], &[o, b]);
            slice_forms(&[b, o], &[b.to_ascii_lowercase(), o.to_ascii_uppercase()]);
        }
        slice_forms(&[b], &[b ^ 0x20]);
        slice_forms(&[], &[b]);
        n += 1;
    }
    slice_forms(b"", b"");
    slice_forms(b"HeLLo, World!", b"hello, wORLD!");
    slice_forms(b"HeLLo, World!", b"hello, wORLD?");
    slice_forms("caf\u{e9} \u{c9}T\u{c9}".as_bytes(), "CAF\u{e9} \u{c9}t\u{c9}".as_bytes());
    // G54: IntExt::from_str_radix against core's, for every radix, over
    // strings around each type's limits
    use stdlite::num::IntExt;
    let mut m = 0;
    for radix in 2..=36u32 {
        for s in ["", "+", "-", "0", "-0", "+1", "z", "Z", "-z", "zz", "10", "-10", "7f", "80", "-80", "-81", "ff", "100", "1_0", " 1",
                  "ffff", "10000", "-8000", "7fffffff", "80000000", "-80000000", "ffffffff", "100000000", "7fffffffffffffff",
                  "8000000000000000", "-8000000000000000", "ffffffffffffffff", "10000000000000000", "1y2p0ij32e8e7", "3w5e11264sgsg"] {
            macro_rules! cmp {
                ($t:ty) => {{
                    let a = match <$t as IntExt>::from_str_radix(s, radix) {
                        stdlite::result::Result::Ok(v) => Ok(v),
                        stdlite::result::Result::Err(e) => Err(format!("{:?}", e.kind())),
                    };
                    let b = <$t>::from_str_radix(s, radix).map_err(|e| format!("{:?}", e.kind()));
                    assert_eq!(a, b, "{} {:?} {}", stringify!($t), s, radix);
                }};
            }
            cmp!(i8); cmp!(i16); cmp!(i32); cmp!(i64); cmp!(isize);
            cmp!(u8); cmp!(u16); cmp!(u32); cmp!(u64); cmp!(usize);
            m += 10;
        }
    }
    println!("from_str_radix: {} cases", m);
    // str's make_ascii_* (in place, through the bytes)
    for t in ["", "a", "Hello, Wörld!", "ß ǅ Σ x", "🦀crab", "MiXeD 123"] {
        let (mut a, mut b) = (String::from(t), String::from(t));
        stdlite::str::StrExt::make_ascii_uppercase(a.as_mut_str());
        b.make_ascii_uppercase();
        assert_eq!(a, b);
        stdlite::str::StrExt::make_ascii_lowercase(a.as_mut_str());
        b.make_ascii_lowercase();
        assert_eq!(a, b, "{:?}", t);
    }
    println!("u8_ascii_check: {} bytes", n);
}
