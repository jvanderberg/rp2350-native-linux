// Host-only: std-lite's U8Ext (G37) against core's u8 methods, by path,
// for every byte (and every pair for eq_ignore_ascii_case). Built and run
// by ../run.sh.
use stdlite::str::U8Ext;

fn main() {
    let mut n = 0;
    for b in 0..=255u8 {
        let a = [
            U8Ext::is_ascii(&b), U8Ext::is_ascii_alphabetic(&b), U8Ext::is_ascii_uppercase(&b), U8Ext::is_ascii_lowercase(&b),
            U8Ext::is_ascii_alphanumeric(&b), U8Ext::is_ascii_digit(&b), U8Ext::is_ascii_hexdigit(&b),
            U8Ext::is_ascii_punctuation(&b), U8Ext::is_ascii_whitespace(&b),
        ];
        let c = [
            b.is_ascii(), b.is_ascii_alphabetic(), b.is_ascii_uppercase(), b.is_ascii_lowercase(), b.is_ascii_alphanumeric(),
            b.is_ascii_digit(), b.is_ascii_hexdigit(), b.is_ascii_punctuation(), b.is_ascii_whitespace(),
        ];
        assert_eq!(a, c, "byte {}", b);
        assert_eq!((U8Ext::to_ascii_uppercase(&b), U8Ext::to_ascii_lowercase(&b)), (b.to_ascii_uppercase(), b.to_ascii_lowercase()));
        for o in 0..=255u8 {
            assert_eq!(U8Ext::eq_ignore_ascii_case(&b, &o), b.eq_ignore_ascii_case(&o));
        }
        n += 1;
    }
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
    println!("u8_ascii_check: {} bytes", n);
}
