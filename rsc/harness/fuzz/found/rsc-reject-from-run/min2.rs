#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct S1 {
    f0: f64,
    f1: u16,
    f2: u32,
    f3: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)]
struct S3 {
    f0: u16,
    f1: (i16, i16),
    f2: i64,
    f3: S1,
}
enum E0 {
    V0(usize, i16, i64),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum E1 {
    #[default] V0,
    V1 { x0: bool, x1: i16 },
    V2(i8, u16),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum E2 {
    #[default] V0,
    V2,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
struct Pair<T> {
    a: T,
    b: T,
}
impl<T: Copy> Pair<T> {
    fn new(a: T, b: T) -> Self {
        Pair { a, b }
    }
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}
fn first<T: Copy>(xs: &[T], d: T) -> T {
    if xs.is_empty() { d } else { xs[0] }
}
fn swap2<A: Copy, B: Copy>(p: (A, B)) -> (B, A) {
    (p.1, p.0)
}
trait Val {
    fn val(&self) -> i64;
}
fn total<T: Val>(xs: &[T]) -> i64 {
    let mut s = 0;
    s
}
trait Make {
    fn make(n: u32) -> Self;
}
impl Make for i8 {
    fn make(n: u32) -> i8 {
        n as i8
    }
}
impl Make for i16 {
    fn make(n: u32) -> i16 {
        n as i16
    }
}
impl Make for i32 {
    fn make(n: u32) -> i32 {
        n as i32
    }
}
impl Val for u8 {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
    }
}
impl Make for u8 {
    fn make(n: u32) -> u8 {
        n as u8
    }
}
impl Make for u16 {
    fn make(n: u32) -> u16 {
        n as u16
    }
}
impl Make for u64 {
    fn make(n: u32) -> u64 {
        n as u64
    }
}
struct Holder<F> {
    f: F,
    n: u32,
}
impl<F> Holder<F> {
    fn run<A, R>(&self, a: A) -> R
    where
        F: Fn(A) -> R,
    {
        (self.f)(a)
    }
}
fn call0<R, F: Fn() -> R>(f: F) -> R {
    f()
}
fn call1<A, R, F: Fn(A) -> R>(f: F, a: A) -> R {
    f(a)
}
fn call2<A, B, R>(f: impl Fn(A, B) -> R, a: A, b: B) -> R {
    f(a, b)
}
fn twice<A, F>(f: F, a: A) -> A
where
    F: Fn(A) -> A,
{
    f(f(a))
}
fn by_ref<R, F: Fn() -> R>(f: &F) -> R {
    f()
}
fn on_ref<T, R, F: Fn(&T) -> R>(x: &T, f: F) -> R {
    f(x)
}
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C, a: A) -> C {
    g(f(a))
}
fn fold_with<T: Copy, F: Fn(T, T) -> T>(xs: &[T], init: T, f: F) -> T {
    let mut acc = init;
    acc
}
impl PartialEq<u16> for S3 {
    fn eq(&self, other: &u16) -> bool {
        self.f0 == *other
    }
}
use std::cmp::Ordering;
impl PartialOrd for S1 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.f0.partial_cmp(&other.f0)
    }
}
impl PartialOrd<u16> for S3 {
    fn partial_cmp(&self, other: &u16) -> Option<Ordering> {
        self.f0.partial_cmp(other)
    }
}
fn largest<T: PartialOrd + Copy>(a: T, b: T) -> T {
    if a > b { a } else { b }
}
struct ErrA(u32);
struct ErrB(u32);
impl From<ErrA> for ErrB {
    fn from(e: ErrA) -> ErrB {
        ErrB(e.0 ^ 1000)
    }
}
fn step(x: i32) -> Result<i32, ErrA> {
    if x % 3 == 0 { Err(ErrA(x as u32)) } else { Ok(x / 2 + 1) }
}
fn chain(x: i32) -> Result<i32, ErrB> {
    let a = step(x)?;
    let b = step(a)?;
    Ok(a ^ b)
}
fn conv_err(x: i32) -> u32 {
    match chain(x) {
        Ok(v) => v as u32,
        Err(ErrB(c)) => c,
    }
}
static G0: [i32; 39] = [1048232792i32; 39];
const C1: [u32; 20] = [88u32; 20];
const C2: bool = false;
const C3: S3 = S3 { f0: 82, f1: (0x3fffi16, -33i16), f2: 7885534926293511797, f3: S1 { f0: 0.0, f1: 42_302, f2: 14u32, f3: 63 } };
fn f5(mut a0: Option<(i32, i32, i64)>, mut a1: E1) -> E2 {
    let v16: i32 = 0;
    let mut v17: [u8; 4] = (match C2 { true => [0u8, 33u8, 84u8, 7], false => [(conv_err(G0[(v16 as usize) % 39]) as u8), ('b19: { if matches!(a0, Some((_, 2i32 | 81 | 1_882_142_609, 0x1))) { break 'b19 (C3.f1.1 as u8); } { let r20: u8 = by_ref(&|| (245u8).checked_add(7u8).unwrap_or(48u8)); r20 } }), 0x91u8, 12u8] });
        println!("f5 {:>3$} {:#03b} {:X}", v16, v16, (on_ref(&(pick(C3.partial_cmp(&S3 { f0: pick((C2 < (match v16 { _ => true, _ => false })), call2(|c50, c51| 20u16, C3.f0, E0::V0(C3.f3.f3, (pick(((G0[(v16 as usize) % 39] / 256i32) == v16), (!(-(2719i16 >> 1))), i16::make(8021)) >> (((((20u32 as i32) & 1073741823) - (G0[31] & 1073741823))).signum() & 15)), C3.f2)), { let r68: u16 = (Holder { f: |c52: (usize, bool)| u16::make(8188), n: 41u32 }).run(('b53: { if (C2 & C2) { break 'b53 swap2((false, ((0b10000usize).overflowing_mul(C3.f3.f3).0 >> (((164u8 & 7) * (v17[(v16 as usize) % 4] & 7)) & 31)))); } (('b54: { if (63i16 <= pick::<i16>(matches!(a1, E1::V1 { x0: _, x1: _ } if (0b1111u64 > call2(|c57: E0, c58: u32| -> u64 { ('b60: { if ((C3.f2 ^ 0b111111111111111111111111111111111111111111111111111111111111111i64) >= call1(|c61: i64| c61, C3.f2)) { break 'b60 17383969552122373660u64; } 91u64 }) }, E0::V0((C3.f3.f0 as usize), C3.f1.1, ('b59: { if ((2usize >= 0x1) || (C3.partial_cmp(&C3) != Some(Ordering::Equal))) { break 'b59 (C3.f2 << (91u16 & 63)); } C3.f2 })), 59u32))), C3.f1.0, ((C3.f1.0) & 15).pow((C3.f3.f2) & 3))) { break 'b54 usize::from(((<u8 as Make>::make(198) | 128) - ((v17[(v16 as usize) % 4] << (3837362617800323393u64 & 7)) & 127))); } ({ let r62: usize = by_ref(&|| C3.f3.f3); r62 } << ({ let r63: i8 = by_ref(&|| <i8 as Make>::make(6877)); r63 } & 31)) }), pick((C3.f1.1 >= C3.f1.0), ((C3 == largest(C3.f0, 100u16)) | (!(10967357410372179422u64).is_power_of_two())), call2(|c64: [usize; 2], c65: Option<i32>| C2, ('b66: { if C2.cmp(&C2).reverse().is_eq() { break 'b66 [pick::<usize>(matches!(v16, -1_222_729_967i32..=69), { let b67: usize = C3.f3.f3; (b67 ^ 89usize) }, C3.f3.f3); 2]; } [0x51usize; 2] }), Some(G0[(v16 as usize) % 39])))) })); r68 }), f1: swap2((<i16 as Make>::make(97053), (((C3.f1.0 >> (C3.f3.f3 & 15)) & <i16 as Make>::make(79469)) | (twice(|c69| ' ', '\u{ff}') as i16)))), f2: ((('b70: { if (C3 != C3.f0) { break 'b70 12i64; } total(&v17[..]) })) >> 1).abs(), f3: ('b71: { if (C3.f3.f0 > call0(|| pick::<f64>(C2,
                C3.f3.f0, 28.378f64))) { break 'b71 S1 { f0: C3.f3.f0, f1: u16::make(20784), f2: (C3.f3.f2 % 255u32), f3: ((((C3.f3.f3 & 32767) * ((C3.f3.f3 >> (<u16 as Make>::make(52600) & 31)) & 32767)) | 2147483648) - ((match ((C3.f2 >> 1) % -1i64) { 0 => (((C3.f3.f3 | 2_147_483_648) - (C3.f3.f3 & 2_147_483_647)) ^ C3.f3.f3), _ => C3.f3.f3 }) & 2147483647)) }; } C3.f3 }) }).is_none(), pick::<(u64,)>(((C3.f1.0 <= C3.f1.0) || C2), (pick::<u64>((fold_with(&G0, first(&G0[..], -2147483647i32), |c72, c73| c72) < ((-(v16 >> 1)) | G0[(v16 as usize) % 39])), 6u64, ((|c74: u64| -> u64 { c74 })(15_196_481_473_049_297_862u64) % (93u64 | 1))),), (((((15u64 | 35_184_372_088_832u64) & 9_223_372_036_854_775_807u64) + (pick((C3.f3.f0 <= C3.f3.f0), 16u64, <u64 as Make>::make(46274)) & 9223372036854775807)) << ((match (0b1111110101111111010010010100100isize % 25isize) { 0 => ((C3.f3.f1 & 127) * (compose(|c75| [50u8, 45u8, 22u8, u8::make(9531), u8::make(26458), (u8::make(68128)).min(128u8)], |c76| C3.f0, C3.f0) & 127)), _ => C3.f3.f1 }) & 63)),)), (pick::<u64>(((conv_err(G0[(v16 as usize) % 39]) as u16) < C3.f0), on_ref(&((match a0 { None => Pair::new(G0[(v16 as usize) % 39], v16), Some((_, p78, _)) if ('\u{e9}').is_digit(7) => Pair { a: ((p78 & 1073741823) + (i32::make(20277) & 1073741823i32)), b: (match C2 { true => ('b83: { if 'Ⅻ'.is_ascii_lowercase() { break 'b83 G0[(p78 as usize) % 39]; } call0(|| v16) }), false => 0x3627be78i32 }) }, None if (((match a1 { E1::V2(_, p80) => (((v17[(p80 as usize) % 4]) & 3).pow((C1[17]) & 3) << (twice(|c81| 51i16, 4095i16) & 7)), E1::V1 { .. } => (match ((v17[(v16 as usize) % 4] % 25u8)).checked_add((if C2 { 29u8 } else { v17[(v16 as usize) % 4] })) { Some(x) => x, None => 53u8 }), E1::V0 => (72isize as u8) }) % 127u8) != 0) => Pair { a: i32::make(69499), b: (8i32).wrapping_add(-1_925_257_577i32) }, w82 => Pair { a: v16, b: G0[(v16 as usize) % 39] } })), |c77| ('b84: { if (0u32 < C3.f3.f2) { break 'b84 u64::make(49420); } pick(false, 9223372036854775808u64, 54u64) })), 72u64),))), |c49| C3.f3.f3) as u32), 1);
    E2::V2
}
fn main() {
}
