//@ max-text: 52704
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct S0 {
    f0: i64,
    f1: Result<u32, &'static str>,
    f2: [bool; 6],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum E1 {
    #[default] V1,
}
struct D1 {
    id: u32,
    v: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
struct Pair<T> {
    a: T,
    b: T,
}
impl<T: Copy> Pair<T> {
    fn get(&self, first: bool) -> T {
        if first { self.a } else { self.b }
    }
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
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
impl Make for i16 {
    fn make(n: u32) -> i16 {
        n as i16
    }
}
impl Val for i32 {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
    }
}
impl Make for i32 {
    fn make(n: u32) -> i32 {
        n as i32
    }
}
impl Make for u8 {
    fn make(n: u32) -> u8 {
        n as u8
    }
}
impl Val for u16 {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
    }
}
impl Make for u64 {
    fn make(n: u32) -> u64 {
        n as u64
    }
}
impl Make for usize {
    fn make(n: u32) -> usize {
        n as usize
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
fn once1<A, R>(f: impl FnOnce(A) -> R, a: A) -> R {
    f(a)
}
fn on_ref<T, R, F: Fn(&T) -> R>(x: &T, f: F) -> R {
    f(x)
}
fn keep<A, R, F: Fn(A) -> R>(f: F) -> F {
    f
}
fn same<T: PartialEq>(a: &T, b: &T) -> bool {
    a == b
}
use std::cmp::Ordering;
fn largest<T: PartialOrd + Copy>(a: T, b: T) -> T {
    if a > b { a } else { b }
}
fn less<T: PartialOrd>(a: &T, b: &T) -> bool {
    a < b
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
static G0: Pair<char> = Pair { a: '~', b: 'Q' };
impl S0 {
    const K1: f32 = 5.82e-16f32;
}
fn f2(a0: (S0,), mut a1: u8, a2: i8, a3: &D1, mut a4: &'static str, mut a5: f32, mut a6: i8, a7: &f64, a8: &[bool], a9: u64) -> bool {
    (-1022068240isize > (a1 as isize))
}
impl S0 {
    fn f3(&self, a0: i32, a1: Vec<f64>, a2: &[u16], a3: &[i32; 5], a4: Pair<u64>, a5: String, a6: &mut [Pair<i32>], a7: (Pair<i32>, [f32; 3], u8)) -> Option<Pair<f32>> {
        let mut v1: f64 = (match a7 { (Pair { a: p2, b: 67108851..0x3ffffff }, _, p3) => -286643.48f64, (Pair { a: p4, b: 1 | 244_854_386 | 843860291 | 0x7ffffffe }, ..) if (!(f2(pick::<(S0,)>((p4 >= i32::make(15556)), ('b5: { if (G0.cmp(&G0) == Ordering::Equal) { break 'b5 ((if (27i16 > 128) { S0 { f0: ((*self).f0 ^ once1(|c6| -> i64 { 5_172_464_036_075_132_707i64 }, [self.f0; 2])), f1: (match a0 { -1173009256 | -536870912 | -333106787 if ((i16::make(86114) % 0x1000i16) != 0) => self.f1, p7 => self.f1 }), f2: (*self).f2 } } else { pick((*self).f2[4], S0 { f0: self.f0, f1: call1(|c8: Option<i32>| -> Result<u32, &'static str> { self.f1 }, pick::<Option<i32>>(self.f2[(a0 as usize) % 6], Some(a0), None)), f2: pick::<[bool; 6]>((82usize <= 99usize), (*self).f2, [matches!(a0, 0b1110001110100101111001001000011), true, ((self.f0 <= self.f0) ^ f2((*self,), a7.2, -89, &D1 { id: 6, v: call1(|c9| ('b10: { if (a7 == a7) { break 'b10 (16777217.0f64 as f32); } (0.5f32 * 3.19e5f32) }), -18.420f32) }, "\u{1F600}!", (((self.f0 ^ -3_161_341_593_996_463_870i64) / ((0b111011011001100000100100101001001000101110111001011110010100000i64 & 4611686018427387903) + 1)) as f32), 98, &92.708f64, &[false, true, call1(|c11: bool| c11, self.f2[(a0 as usize) % 6])], u64::make(6117))), call1(|c12: bool| false, pick::<bool>(false, false, false)), pick::<bool>(less(&p4, &p4), ((self.f0 % 15i64) != 0), call_once(|| self.f2[(a0 as usize) % 6])), (*self).f2[(p4 as usize) % 6]]) }, *self) }),); } (pick::<S0>(((-669i16 % 2048i16) > 0), *self, *self),) }), pick::<(S0,)>((0x47i16 >= 75i16), (*self,), pick::<(S0,)>((*self).f2[(p4 as usize) % 6], (S0 { f2: (*self).f2, ..*self },), ((match p4 { 14 => S0 { f0: -3568884462927603618, f1: (*self).f1, f2: (match a7 { (_, ..) => self.f2, (Pair { a: p17 @ 65i32..=141855730, b: p18 }, ..) if (((24i8 & -10i8) % 4i8) == 0) => self.f2, (Pair { a: p19 @ -536870911i32..=65i32, b: 1703822375i32 }, ..) => self.f2, w23 => (*self).f2 }) }, 0x20001..=1_308_830_280i32 => S0 { f0: (*self).f0, f1: pick((a4.b < a4.b), Err(pick(self.f2[(a0 as usize) % 6],
                "0123456789", (|c24: S0| "x y z")(*self))), self.f1), f2: [self.f2[(a0 as usize) % 6]; 6] }, p13 @ -485_721_620..=44 if true => *self, _ => *self }),)))), (143 / (<u8 as Make>::make(5676) | 1)), -71, &D1 { id: 7, v: ((S0::K1 / (|c25: u64| -> f32 { a7.1[(a0 as usize) % 3] })(a4.b)) - a7.1[(p4 as usize) % 3]) }, "caf\u{e9}", (match a7 { (Pair { a: -1540821912 | -256, b: _ }, [p26, p27, p28], _) => p26, (_, [p29, p30, p31], 0b100 | 40 | 78) if f2((('b32: { if self.f2[5] { break 'b32 *self; } pick(self.f2[(p4 as usize) % 6], *self, *self) }),), (usize::make(51921) as u8), ((-116i8 & 63) - (call1(|c33| (-102i8 / ((-120i8 & 63) + 1)), (a0 <= 88i32)) & 63)), &D1 { id: 8, v: (if ((p31 + p31) > (a7.1[2] * 978078.549542)) { (if ((a2[(p4 as usize) % a2.len()] % 0x2000u16) == 0) { a7.1[(a0 as usize) % 3] } else { p31 }) } else { S0::K1 }) }, "\u{1F600}!", ('b34: { if (matches!(p4, -669_511_634..-669_511_590 if (0x50u16 > (a1.len() as u16))) & ((*self).f2[(a0 as usize) % 6] > self.f2[5])) { break 'b34 call1(|c35: u32| 100.0f32, 31u32); } call1(|c36: f32| -90.612f32, (-2_147_483_647isize as f32)) }), (1i8 % 8i8), &(p29 as f64), &[self.f2[(a0 as usize) % 6], pick((!self.f2[0]), pick(self.f2[(a0 as usize) % 6], self.f2[(a0 as usize) % 6], self.f2[(p4 as usize) % 6]), self.f2[(p4 as usize) % 6]), f2((S0 { f0: total(a2), f1: ('b37: { if f2(pick(((a4.b % 3u64) == 0), (*self,), (pick::<S0>((a4.a != a4.b), *self, *self),)), a7.2, on_ref(&(*a3)[(p4 as usize) % 5], |c38| -63i8), &D1 { id: 9, v: (p29 + (7.27e0 * p30)) }, "x y z", pick::<f32>(same(&a7, &a7), largest(pick((*self).f2[(a0 as usize) % 6], S0::K1, 747221.873f32), -800146.5806f32), (match a0 { -2147483648..67 => S0::K1, -1_073_741_825i32 if (((*self).f2[(p4 as usize) % 6] == (11384170620456618920u64 <= a4.b)) != ((&p4).val() != (*self).f0)) => p29, 64..=332164641 => a7.1[(p4 as usize) % 3], -333_313_135..=-2047 => 22.96f32, w39 => p30 })), (-17i8 | (a5.len() as i8)), &21.686f64, &[once1(|c40| ((1u8 % 64u8) == 0), call1(|c41: &'static str| c41, "tab\there"))], ((a4.a & 2_147_483_647) * (((417890 & 23i32) as u64) & 2147483647))) { break 'b37 (*self).f1; } self.f1 }),
                ..*self },), (<u8 as Make>::make(95170) / (a7.2 | 1)), i8::from(keep(|c42: [f32; 3]| true)(a7.1)), &D1 { id: 10, v: pick((!(a0 >= p4)), twice(|c43: f32| (S0::K1 * S0::K1), p30), (p30 + largest(p30, p31))) }, "tab\there", pick((a7.1[(a0 as usize) % 3] == (a7.1[(p4 as usize) % 3] / p31)), pick::<f32>((a2[(a0 as usize) % a2.len()] <= 19178), (p30 * p29), p31), p30), (conv_err((((a7.0.b & 1073741823) - (a3[1] & 1073741823)) ^ 37i32)) as i8), &1e-7f64, &[false, (!(true == false)), ('b44: { if (a7.partial_cmp(&a7) == Some(Ordering::Greater)) { break 'b44 self.f2[(p4 as usize) % 6]; } pick((*self).f2[(a0 as usize) % 6], self.f2[(p4 as usize) % 6], (*self).f2[(a0 as usize) % 6]) })], pick::<u64>((a4.b == a4.b), a4.b, a4.get((765997.1f64 > 287421.49)))), self.f2[(p4 as usize) % 6]], (if ((794186124isize % -524288isize) == 0) { (a4.b ^ (a5.len() as u64)) } else { u64::make(65180) })) => a7.1[(p4 as usize) % 3], (Pair { a: -536870922..-536870911, b: p45 }, [p46, p47, p48], 99) if ((((98i16 / 0b10000i16) & 127) * (18i16 & 127i16)) > (keep(|c49: Result<i8, E1>| 51i16)(Ok(pick((true && false), (conv_err(a3[3]) as i8), call1(|c50| c50, -29i8)))) & (40 & 93))) => 3.93e8f32, _ => a7.1[(p4 as usize) % 3] }), { let b52: i8 = 115i8; (b52 ^ ((-97i8 & 7) * (-22i8 & 7))) }, &5.50e180f64, &[self.f2[(a0 as usize) % 6]], a4.a) && self.f2[4])) => -288054.4f64, (Pair { a: 0xdi32, b: 0b11000 | 1_064_250_959 | 2100285214i32 }, [p53, p54, p55], 43 | 65 | 77 | 138) if self.f2[0] => -767452.5073f64, (p56, [p57, p58, p59], 79..=96) => 1.11e-75f64, (Pair { a: _, b: _ }, [p60, p61, _], 0b1101000) => -0.0f64, _ => f64::NAN });
        let mut k111: u32 = 0;
        Some(Pair { a: (-S0::K1), b: pick((a7.2 > a7.2), (-S0::K1), a7.1[(k111 as usize) % 3]) })
    }
}
fn main() {
}
