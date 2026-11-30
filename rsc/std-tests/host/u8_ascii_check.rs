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
    println!("u8_ascii_check: {} bytes", n);
}
