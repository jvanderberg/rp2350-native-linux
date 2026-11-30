// Host-only: G85's TryFrom and TryInto impls (std/num.rs, std/char.rs)
// against core's, by path: every integer pair without a lossless From,
// over the edges of every type, the results and the errors' Debug and
// Display; TryInto through std-lite's blanket impl; char from u32 and u8,
// u16 from char; G152's [T; N] from &[T]. Built and run by ../run.sh.
use stdlite::convert::{TryFrom as STryFrom, TryInto as STryInto};
use stdlite::result::Result as SResult;

fn r<T, E>(x: SResult<T, E>) -> Result<T, E> {
    match x {
        SResult::Ok(v) => Ok(v),
        SResult::Err(e) => Err(e),
    }
}

macro_rules! pair {
    ($a:ty, $b:ty, $v:expr) => {{
        let v = $v as $a;
        let x = r(<$b as STryFrom<$a>>::try_from(v)).map_err(|e| (format!("{:?}", e), e.to_string(), format!("[{:>50}]", e)));
        let y = <$b as TryFrom<$a>>::try_from(v).map_err(|e| (format!("{:?}", e), e.to_string(), format!("[{:>50}]", e)));
        assert_eq!(x, y, "{} -> {}: {}", stringify!($a), stringify!($b), v);
        let z: SResult<$b, _> = STryInto::try_into(v);
        assert_eq!(r(z).ok(), y.ok());
        1
    }};
}

fn main() {
    let mut vals: Vec<i128> = vec![0, 1, -1, 2, -2];
    for k in [7, 8, 15, 16, 31, 32, 63, 64] {
        let p = 1i128 << k;
        vals.extend([p - 1, p, p + 1, -p, -p - 1, -p + 1]);
    }
    let mut n = 0;
    for &v in &vals {
        n += pair!(i8, u8, v);
        n += pair!(i8, u16, v);
        n += pair!(i8, u32, v);
        n += pair!(i8, u64, v);
        n += pair!(i8, usize, v);
        n += pair!(i16, i8, v);
        n += pair!(i16, u8, v);
        n += pair!(i16, u16, v);
        n += pair!(i16, u32, v);
        n += pair!(i16, u64, v);
        n += pair!(i16, usize, v);
        n += pair!(i32, i8, v);
        n += pair!(i32, i16, v);
        n += pair!(i32, isize, v);
        n += pair!(i32, u8, v);
        n += pair!(i32, u16, v);
        n += pair!(i32, u32, v);
        n += pair!(i32, u64, v);
        n += pair!(i32, usize, v);
        n += pair!(i64, i8, v);
        n += pair!(i64, i16, v);
        n += pair!(i64, i32, v);
        n += pair!(i64, isize, v);
        n += pair!(i64, u8, v);
        n += pair!(i64, u16, v);
        n += pair!(i64, u32, v);
        n += pair!(i64, u64, v);
        n += pair!(i64, usize, v);
        n += pair!(isize, i8, v);
        n += pair!(isize, i16, v);
        n += pair!(isize, i32, v);
        n += pair!(isize, i64, v);
        n += pair!(isize, u8, v);
        n += pair!(isize, u16, v);
        n += pair!(isize, u32, v);
        n += pair!(isize, u64, v);
        n += pair!(isize, usize, v);
        n += pair!(u8, i8, v);
        n += pair!(u16, i8, v);
        n += pair!(u16, i16, v);
        n += pair!(u16, isize, v);
        n += pair!(u16, u8, v);
        n += pair!(u32, i8, v);
        n += pair!(u32, i16, v);
        n += pair!(u32, i32, v);
        n += pair!(u32, isize, v);
        n += pair!(u32, u8, v);
        n += pair!(u32, u16, v);
        n += pair!(u32, usize, v);
        n += pair!(u64, i8, v);
        n += pair!(u64, i16, v);
        n += pair!(u64, i32, v);
        n += pair!(u64, i64, v);
        n += pair!(u64, isize, v);
        n += pair!(u64, u8, v);
        n += pair!(u64, u16, v);
        n += pair!(u64, u32, v);
        n += pair!(u64, usize, v);
        n += pair!(usize, i8, v);
        n += pair!(usize, i16, v);
        n += pair!(usize, i32, v);
        n += pair!(usize, i64, v);
        n += pair!(usize, isize, v);
        n += pair!(usize, u8, v);
        n += pair!(usize, u16, v);
        n += pair!(usize, u32, v);
        n += pair!(usize, u64, v);
    }
    // char
    for i in [0u32, 0x41, 0x7F, 0xFF, 0x100, 0xD7FF, 0xD800, 0xDFFF, 0xE000, 0xFFFF, 0x10000, 0x10FFFF, 0x110000, u32::MAX] {
        let x = r(<char as STryFrom<u32>>::try_from(i)).map_err(|e| (format!("{:?}", e), e.to_string()));
        let y = <char as TryFrom<u32>>::try_from(i).map_err(|e| (format!("{:?}", e), e.to_string()));
        assert_eq!(x, y, "char {:x}", i);
        if let Ok(c) = y {
            let x = r(<u8 as STryFrom<char>>::try_from(c)).map_err(|e| (format!("{:?}", e), e.to_string()));
            let y = <u8 as TryFrom<char>>::try_from(c).map_err(|e| (format!("{:?}", e), e.to_string()));
            assert_eq!(x, y);
            let x = r(<u16 as STryFrom<char>>::try_from(c)).map_err(|e| format!("{:?} {}", e, e));
            let y = <u16 as TryFrom<char>>::try_from(c).map_err(|e| format!("{:?} {}", e, e));
            assert_eq!(x, y);
            n += 2;
        }
        n += 1;
    }
    // G152: [T; N] from &[T], every length 0..=6 for N = 0, 1, 3, 4
    let src = [3i32, -1, 4, 1, -5, 9];
    macro_rules! arr {
        ($n:expr, $s:expr) => {{
            let x = r(<[i32; $n] as STryFrom<&[i32]>>::try_from($s)).map_err(|e| (format!("{:?}", e), e.to_string(), format!("[{:>40}]", e)));
            let y = <[i32; $n] as TryFrom<&[i32]>>::try_from($s).map_err(|e| (format!("{:?}", e), e.to_string(), format!("[{:>40}]", e)));
            assert_eq!(x, y, "[i32; {}] from {:?}", $n, $s);
            1
        }};
    }
    for k in 0..=src.len() {
        n += arr!(0, &src[..k]) + arr!(1, &src[..k]) + arr!(3, &src[k / 2..k]) + arr!(4, &src[..k]);
    }
    println!("tryfrom_check: {} cases", n);
}
