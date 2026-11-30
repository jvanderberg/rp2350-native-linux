#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)]
enum E1 {
    V0(i16, i32, f32),
    #[default] V1,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum E3 {
    #[default] V0,
}
enum E4 {
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum E5 {
    #[default] V1,
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}
fn first<T: Copy>(xs: &[T], d: T) -> T {
    if xs.is_empty() { d } else { xs[0] }
}
trait Make {
    fn make(n: u32) -> Self;
}
impl Make for i16 {
    fn make(n: u32) -> i16 {
        n as i16
    }
}
impl Make for u8 {
    fn make(n: u32) -> u8 {
        n as u8
    }
}
impl Make for u64 {
    fn make(n: u32) -> u64 {
        n as u64
    }
}
fn call1<A, R, F: Fn(A) -> R>(f: F, a: A) -> R {
    f(a)
}
fn twice<A, F>(f: F, a: A) -> A
where
    F: Fn(A) -> A,
{
    f(f(a))
}
fn call_once<R, F: FnOnce() -> R>(f: F) -> R {
    f()
}
fn keep<A, R, F: Fn(A) -> R>(f: F) -> F {
    f
}
use std::cmp::Ordering;
fn order<T: Ord>(a: &T, b: &T) -> i32 {
    match a.cmp(b) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}
const C0: [i8; 26] = [21i8; 26];
fn f1(a0: &[u8], a1: (Result<i32, E4>, E3), a2: i64, a3: &mut i8, a4: Vec<u8>) -> E3 {
    a1.1
}
fn f2(mut a0: E3, a1: Option<u16>, a2: u32, a3: &mut &'static str, a4: &mut Result<Result<u32, &'static str>, u8>, a5: i8, a6: Option<u16>, a7: Result<E1, u8>, a8: Option<bool>) -> Option<E5> {
    let v1: u8 = 7;
    let mut o2: Option<u32> = Some(0);
    while let Some(n3) = o2 {
        o2 = if n3 == 0 { None } else { Some(n3 - 1) };
        {
            let mut w5: Vec<u8> = vec![106u8, 34u8, 46u8, 46u8, 73u8, v1, 0x31u8, 127];
            println!("f2 it {:?}", w5.into_iter().skip(4).map(|x6: u8| { println!("f2 fx {:?}", x6); x6 }).zip((6u32..0x7u32)).map(|(x7, x8)| <u64 as Make>::make(x8)).count());
        }
    }
    (if (f64::NAN).is_nan() { None } else { Some(pick::<E5>((a5 < 0), E5::V1, E5::V1)) })
}
fn main_body() {
    let mut m2: u32 = 0x55;
    let mut m6: u32 = m2;
    let mut m7: [i64; 4] = [5_447_650_656_863_113_467i64; 4];
    let mut m9: [u8; 3] = [(pick(true, 66u8, 0b1u8) ^ 0u8), ((<u8 as Make>::make(44698)).trailing_zeros() as u8), ('b10: { if ('\u{e9}').is_ascii_alphanumeric() { break 'b10 0x1u8; } ((2u8 | 128u8) - (1u8 & 127)) })];
    let mut m11: i8 = 93;
    let r12: E3 = f1(&m9, (Ok((-1)), E3::V0), first(&m7[..], m7[(m6 as usize) % 4]), &mut m11, vec![m9[(m6 as usize) % 3]]);
    let mut m13: &'static str = "caf\u{e9}";
    let mut m14: Result<Result<u32, &'static str>, u8> = Ok(Err("0123456789"));
    let r23: Option<E5> = f2(r12, (if ('İ'.is_lowercase() || (2_904_156_971_021_516_922u64 >= 36)) { None } else { Some(pick::<u16>((false | false), 63_305u16, pick(true, 8u16, 31236u16))) }), twice(|c15: u32| pick::<u32>(false, m6, call_once(move || 67_108_863u32)), 64u32), &mut m13, &mut m14, ('b16: { if (43u64 < 12_272_225_319_927_072_381) { break 'b16 call_once(move || m11); } ((C0[(m11 as usize) % 26] % i8::MIN) | C0[(m2 as usize) % 26]) }), pick::<Option<u16>>(((order(&m7, &m7) < 0) && m6.cmp(&1u32).is_le()), Some(((14_987u16 | 32768) - (pick(false, 19816u16, 0x3a94u16) & 32767))), Some(65535u16)), call1(|c17: Option<i8>| -> Result<E1, u8> { pick((54u16).is_power_of_two(), Ok(E1::V0((13093 ^ -26508), 0x64i32, (592949.0 + 388023.76f32))), Ok(E1::V0(i16::make(77235), 0, ((-874132.79274f32 % -92.478) + pick::<f32>(false, -33.415f32, 2.88e5f32))))) }, None), (match m6 { 0x0 | 92 | 65_537 | 1152270764 if (('b18: { if (1073741825i32 <= 46) { break 'b18 78i32; } 0x274691dei32 }) < twice(|c19| -> i32 { (c19 & c19) }, 0i32)) => twice(|c21: Option<bool>| -> Option<bool> { c21 }, Some((m11.cmp(&m11) == Ordering::Less))), 898663740 if '\u{4e2d}'.is_digit(36) => Some(pick::<bool>((!false), keep(|c22: (i8,)| -> bool { true })((m11,)), '\u{10FFFF}'.is_lowercase())), 94 | 0b11111111111111111111111111111110 if (35i32 >= 27i32) => Some(((0u16 % 16u16) == 0)), w20 => Some(((-20.696f32 == 59.690) == (match r12 { E3::V0 => true, _ => false }))) }));
}
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
fn main() -> io::Result<()> {
    main_body();
    Ok(())
}
