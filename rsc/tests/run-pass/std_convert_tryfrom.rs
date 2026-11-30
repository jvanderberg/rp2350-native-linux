//@ milestone: M6
//@ std-lite: oracle-only
// G85: TryFrom and TryInto: the integer impls (both bounds, the errors'
// Debug and Display), the blanket impls over From (Infallible) and
// TryFrom, char from u32 and u8 from char, `?` through From<Infallible>,
// a user impl, the paths.
// (G120: beside core's blanket TryFrom, rsc can't project a call's
// `Error`, E0282, so each result's type is written.)
use std::char::{CharTryFromError, TryFromCharError};
use std::convert::{Infallible, TryFrom, TryInto};
use std::num::TryFromIntError;

type R<T> = Result<T, TryFromIntError>;

#[derive(Debug)]
struct Even(u32);

impl TryFrom<u32> for Even {
    type Error = String;
    fn try_from(v: u32) -> Result<Even, String> {
        if v % 2 == 0 { Ok(Even(v)) } else { Err(format!("{} is odd", v)) }
    }
}

fn pack(a: i64, b: u16) -> R<(u8, u32)> {
    let x: R<u8> = u8::try_from(a);
    let y: Result<u32, Infallible> = u32::try_from(b);
    Ok((x?, y?))
}

fn main() {
    let (a, b, c): (R<u8>, R<u8>, R<u8>) = (u8::try_from(255i32), u8::try_from(256i32), u8::try_from(-1i32));
    println!("{:?} {:?} {:?}", a, b, c);
    let d: R<i8> = i8::try_from(200u8);
    let e: R<usize> = usize::try_from(-1i64);
    println!("{:?} {:?}", d, e.is_err());
    let small: R<u16> = 70000u32.try_into();
    let ok: R<i16> = 300u64.try_into();
    println!("{} {:?}", small.unwrap_or(65535), ok);
    let f: R<u8> = u8::try_from(1000u32);
    match f {
        Ok(v) => println!("{}", v),
        Err(e) => println!("[{}] [{:>50}]", e, e),
    }
    let (g, h): (Result<u32, Infallible>, Result<i64, Infallible>) = (u32::try_from(5u8), i64::try_from(-3i32));
    println!("{:?} {:?}", g, h);
    println!("{:?} {:?}", pack(7, 9), pack(300, 9));
    let cs: [Result<char, CharTryFromError>; 3] = [char::try_from(0x41u32), char::try_from(0xD800u32), char::try_from(0x1F980u32)];
    println!("{:?}", cs);
    let big: Result<char, CharTryFromError> = char::try_from(0x110000u32);
    match big {
        Ok(c) => println!("{}", c),
        Err(e) => println!("{} / {:?}", e, e),
    }
    let bs: [Result<u8, TryFromCharError>; 3] = [u8::try_from('a'), u8::try_from('é'), u8::try_from('ł')];
    println!("{:?}", bs);
    let l: Result<u8, TryFromCharError> = u8::try_from('ł');
    match l {
        Ok(b) => println!("{}", b),
        Err(e) => println!("{} / {:?}", e, e),
    }
    let even: Result<Even, String> = Even::try_from(4u32);
    let odd: Result<Even, String> = 7u32.try_into();
    println!("{:?} {:?}", even.map(|e| e.0), odd);
    let total: u8 = [10u32, 20, 30]
        .iter()
        .map(|&x| {
            let b: R<u8> = u8::try_from(x);
            b.unwrap()
        })
        .sum();
    println!("{}", total);
}
