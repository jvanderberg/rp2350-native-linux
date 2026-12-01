//@ milestone: M6
//@ std-lite: oracle-only
// G204: TryFrom<&[T]> for &[T; N] and TryFrom<&mut [T]> for &mut [T; N]
// (no T: Copy): try_into() to an array reference, a header field written
// in place through split_at_mut, <&[T; N]>::try_from, non-Copy elements,
// and a wrong length.
use std::convert::{TryFrom, TryInto};

fn header(buf: &mut [u8]) -> u16 {
    let (head, _rest) = buf.split_at_mut(4);
    let h: &mut [u8; 4] = head.try_into().unwrap();
    h[0] = 0xAB;
    u16::from_le_bytes([h[0], h[1]])
}

fn main() {
    let v = vec![1u8, 2, 3, 4, 5];
    let r: &[u8; 4] = v[..4].try_into().unwrap();
    println!("{:?} {}", r, r.len());

    let mut w = vec![1u8, 2, 3, 4, 5];
    let m: &mut [u8; 2] = (&mut w[1..3]).try_into().unwrap();
    m[0] = 9;
    m[1] += 10;
    println!("{:?}", w);

    let a = [1u8, 2, 3];
    let r3 = <&[u8; 3]>::try_from(&a[..]).unwrap();
    let e = <[u8; 2]>::try_from(&a[..]).is_err();
    println!("{:?} {}", r3, e);

    let mut buf = [0u8, 0x12, 7, 8, 9, 10];
    println!("{:#x} {:?}", header(&mut buf), buf);

    let s = vec![String::from("a"), String::from("bc")];
    let rs: &[String; 2] = s.as_slice().try_into().unwrap();
    println!("{} {}", rs[0], rs[1].len());

    let bad: Result<&[u8; 3], _> = v[..2].try_into();
    match bad {
        Ok(x) => println!("ok {:?}", x),
        Err(e) => println!("err {:?} {}", e, e),
    }
    let mut z = [1u32, 2, 3];
    let bm: Result<&mut [u32; 2], _> = (&mut z[..]).try_into();
    println!("{}", bm.is_err());
}
