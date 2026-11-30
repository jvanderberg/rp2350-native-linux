//@ milestone: M6
//@ std-lite: oracle-only
// G152: TryFrom<&[T]> for [T; N]: try_into() and <[T; N]>::try_from on
// sub-slices (the board idiom `u16::from_le_bytes(b[4..6].try_into()
// .unwrap())`), a wrong length (TryFromSliceError's Debug and Display),
// non-u8 element types, N = 0, and unwrap's panic on a short slice.
use std::convert::TryFrom;
use std::convert::TryInto;

fn main() {
    let bytes: Vec<u8> = vec![0x78, 0x56, 0x34, 0x12, 0xcd, 0xab, 9];
    let h: [u8; 4] = (&bytes[..4]).try_into().unwrap();
    println!("{:?} {:x}", h, u32::from_le_bytes(h));
    let w: [u8; 2] = (&bytes[4..6]).try_into().unwrap();
    println!("{:x}", u16::from_le_bytes(w));
    let r: Result<[u8; 4], _> = <[u8; 4]>::try_from(&bytes[1..]);
    match r {
        Ok(a) => println!("ok {:?}", a),
        Err(e) => println!("err {:?} [{}] [{:>34}]", e, e, e),
    }
    let ws = [10i64, -20, 30];
    let a3: [i64; 3] = (&ws[..]).try_into().unwrap();
    let a2 = <[i64; 2]>::try_from(&ws[1..]).unwrap();
    println!("{:?} {:?}", a3, a2);
    let e: [char; 0] = (&['x'][..0]).try_into().unwrap();
    println!("{:?}", e);
    let words = ["a", "bc", "def"];
    let p: [&str; 2] = (&words[1..]).try_into().unwrap();
    println!("{:?}", p);
    let short: [u8; 8] = (&bytes[..]).try_into().unwrap();
    println!("{:?}", short);
}
