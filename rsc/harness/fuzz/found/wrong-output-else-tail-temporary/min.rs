#[derive(Clone, Copy, Debug, PartialEq)]
struct S0 {
    f0: Pair<f32>,
    f1: f64,
    f2: Option<u8>,
    f3: i16,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum E0 {
    V0 { x0: i16, x1: char },
    V1(i32),
}
struct D0 {
    id: u32,
    v: i32,
}
impl Drop for D0 {
    fn drop(&mut self) {
        println!("drop D0 {} {}", self.id, self.v);
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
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
trait Val {
    fn val(&self) -> i64;
    fn twice(&self) -> i64 {
        self.val() + self.val()
    }
}
fn total<T: Val>(xs: &[T]) -> i64 {
    let mut s = 0;
    s
}
trait Make {
    fn make(n: u32) -> Self;
}
fn build<T: Make + Val>(n: u32) -> i64 {
    T::make(n).val() + T::make(n).twice()
}
impl Val for i16 {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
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
impl Val for u32 {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
    }
}
impl Make for u32 {
    fn make(n: u32) -> u32 {
        n as u32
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
impl Val for S0 {
    fn val(&self) -> i64 {
        self.f3.val()
    }
}
const C0: u32 = 0xfffffffeu32;
const C1: [i32; 4] = [-7i32; 4];
fn add_i32(a: i32, b: i32) -> i32 {
    if (b > 0 && a > i32::MAX - b) || (b < 0 && a < i32::MIN - b) { a } else { a + b }
}
fn add_i64(a: i64, b: i64) -> i64 {
    if (b > 0 && a > i64::MAX - b) || (b < 0 && a < i64::MIN - b) { a } else { a + b }
}
fn div_i32(a: i32, b: i32) -> i32 {
    if b == 0 || (a == i32::MIN && b == -1) { a } else { a / b }
}
fn div_i64(a: i64, b: i64) -> i64 {
    if b == 0 || (a == i64::MIN && b == -1) { a } else { a / b }
}
fn div_usize(a: usize, b: usize) -> usize {
    if b == 0 { a } else { a / b }
}
fn mul_i16(a: i16, b: i16) -> i16 {
    let p = a as i32 * b as i32;
    if p > i16::MAX as i32 || p < i16::MIN as i32 { a } else { a * b }
}
fn mul_i64(a: i64, b: i64) -> i64 {
    if a > -2147483648 && a < 2147483648 && b > -2147483648 && b < 2147483648 { a * b } else { a ^ b }
}
fn mul_isize(a: isize, b: isize) -> isize {
    let p = a as i64 * b as i64;
    if p > isize::MAX as i64 || p < isize::MIN as i64 { a } else { a * b }
}
fn sub_i16(a: i16, b: i16) -> i16 {
    if (b < 0 && a > i16::MAX + b) || (b > 0 && a < i16::MIN + b) { a } else { a - b }
}
fn f1(a0: &[u16], mut a1: E0, a2: &[u16; 3], a3: &Option<D0>) -> S0 {
    let mut v1: u8 = 168;
    let mut k2: u32 = 0;
    let mut v40: i64 = (&v1).val();
    let v84: f32 = (match C0 { 23 | 2_214_932_407 => (match v1 { p86 @ 3..=189 => -74.611f32, _ => -766837.17f32 }), 13 => 4294967296.0f32, 33554433..=268435457 if (!(2u64 >= 0xfffffffffffffffe)) => (-4.7e25f32), 2 | 29u32 | 1122799590u32 | 1_903_689_060 => 0.0f32, _ => pick::<f32>((!(0x800i16 != 96)), 3.67e22f32, (--68.233f32)) });
    S0 { f0: Pair::new(v84, v84), f1: (match k2 { p90 @ 2..=3673497319 if (k2 > pick::<u32>((a0[(v1 as usize) % a0.len()] != (*a2)[(C0 as usize) % 3]), C0, (match a1 { E0::V1(..) => p90, E0::V0 { x0: p94, x1: p95 } => k2 }))) => pick::<f64>(false, (v40 as f64), 1.36e78f64), p97 @ 1..=0x54 => -100.634f64, 0 | 17 | 31 if (!((&C0).val() != div_i64(42i64, v40))) => (if false { 2.5e122f64 } else { -913582.45f64 }), p98 => (if (-1373868618isize <= 44) { (29u16 as f64) } else { 40855.0f64 }) }), f2: Some(65u8), f3: mul_i16(i16::make(76846), (if (!(!false)) { 0x4di16 } else { 17966i16 })) }
}
fn f3(a0: [E0; 5], a1: [i32; 5], a2: &[usize], a3: u32, mut a4: [i64; 3], mut a5: u64, a6: &D0) -> i32 {
    first(&a1[..], 0x0i32)
}
fn main() {
    let mut m1: [S0; 3] = [S0 { f0: Pair { a: -101054.989628f32, b: 46.22f32 }, f1: -34.605, f2: Some((-489625.954301f32 as u8)), f3: { let b2: i16 = -7i16; b2 } }, S0 { f0: Pair { a: 4.97e-5f32, b: (-1003770187isize as f32) }, f1: -87.682, f2: Some(0b101u8), f3: 61 }, (if (C0 == 72) { S0 { f0: Pair::new(8.77e-12f32, 1e10f32), f1: 5.24e-33, f2: None, f3: 2990 } } else { S0 { f0: Pair::new((90i16 as f32), (if (-32767i16 != 26) { 37.111f32 } else { 65536.0f32 })), f1: -28.202, f2: None, f3: { let b3: i16 = i16::make(91536); b3 } } })];
    let mut m4: ((i32, i32, bool), i8, E0) = ((pick::<i32>((match C0 { _ => true, _ => false }), (2147483646isize as i32), (match C0 { p5 @ 72u32..=3671168834u32 => 2097151i32, w6 => add_i32(C1[(w6 as usize) % 4], C1[2]) })), C1[(C0 as usize) % 4], ((m1[2].f0.a - m1[(C0 as usize) % 3].f0.b) != pick::<f32>((C1 == C1), ((253480.15462f32 + m1[(C0 as usize) % 3].f0.a) % pick(true, m1[(C0 as usize) % 3].f0.a, -84.333f32)), (m1[(C0 as usize) % 3].f0.a - (m1[(C0 as usize) % 3].f0.a % -44524.077118f32))))), (2_883_286_599usize as i8), E0::V1(f3([E0::V0 { x0: { let b7: i16 = ('\u{ff}' as i16); (b7 ^ sub_i16(pick((12usize >= 1580437715), -32_625i16, (13i16 & m1[(C0 as usize) % 3].f3)), m1[2].f3)) }, x1: '\t' }, (if (C1 == C1) { E0::V1(((C1[3] & 1073741823) - (C1[1] & 1073741823))) } else { E0::V1({ let b8: i32 = -616361742i32; (b8 ^ pick::<i32>((99u64 <= 3302623082324297040), ((C1[(C0 as usize) % 4] / ((C1[0] & 1073741823) + 1)) >> (56u8 & 31)), first(&C1[..], C1[(C0 as usize) % 4]))) }) }), E0::V0 { x0: i16::make(85232), x1: '\u{1F600}' }, E0::V1((pick::<i32>(false, (C1[(C0 as usize) % 4] ^ C1[(C0 as usize) % 4]), ((i32::make(59450) & 1073741823) + (C1[0] & 1073741823))) % ((((0i32 | (-(C1[0] >> 1))) % (((if (m1[1].f1 < m1[1].f1) { (C1[(C0 as usize) % 4] ^ 1_608_240_370i32) } else { 89i32 }) & 1073741823) + 1)) & 1073741823) + 1))), E0::V1((-(C1[2] >> 1)))], [C1[(C0 as usize) % 4], C1[(C0 as usize) % 4], (if (m1 == [f1(&[8u16], (if (C1[0] > 1) { pick::<E0>((C1 == pick::<[i32; 4]>((!true), C1, C1)), E0::V1(i32::make(50191)), E0::V1(C1[(C0 as usize) % 4])) } else { E0::V1(f3([E0::V0 { x0: ((90usize as i16) & (m1[(C0 as usize) % 3].f3 & ((-11 & 127) * (m1[(C0 as usize) % 3].f3 & 127)))), x1: '_' }, E0::V0 { x0: m1[2].f3, x1: pick::<char>((48usize < 37), '9', pick((0x7ei8 == (-4523467646097547194i64 as i8)), '\u{3bb}', '\u{e9}')) }, E0::V0 { x0: m1[1].f3, x1: (pick(((m1[(C0 as usize) % 3].f0.a / 4.84e-16f32) < m1[(C0 as usize) % 3].f0.b), 252u8, (((-656124075isize & 1073741823) + (840447312isize & 1073741823)) as u8)) as char) }, E0::V1(((((33554431 & 1073741823) + (C1[(C0 as usize) % 4] & 1073741823)) << (mul_isize(-1_692_346_773isize, 0isize) & 31)) | ((C1[(C0 as usize) % 4] & 1073741823) - (pick::<i32>((-127i8 >= 86i8), C1[0], C1[(C0 as usize) % 4]) & 1073741823)))), E0::V0 { x0: ((m1[(C0 as usize) % 3].f3 & 127i16) * (pick((C1 == [C1[2], C1[(C0 as usize) % 4], C1[3], C1[2]]), m1[(C0 as usize) % 3].f3, pick::<i16>((true && false), m1[0].f3, m1[(C0 as usize) % 3].f3)) & 127)), x1: pick((!false), pick((-4671830188458041469i64 <= add_i64(262144i64, -3i64)), '\'', 'a'), pick::<char>((pick(true, m1[(C0 as usize) % 3].f3, m1[(C0 as usize) % 3].f3) < (m1[(C0 as usize) % 3].f3 % ((m1[(C0 as usize) % 3].f3 & 16383) + 1))), '0', (if false { '_' } else { 'Q' }))) }], [-176_707_321i32; 5], &[63usize, (((0b10001usize | 2147483648) - (((m1[(C0 as usize) % 3].f3 as usize) >> ((!6095306755571673624i64) & 31)) & 2147483647)) | usize::make(86462)), ((u16::make(49806) | 4095u16) as usize), (if (C1[2] <= C1[(C0 as usize) % 4]) { 3285994495usize } else { 0x27usize })], pick((39_629u16 > u16::make(46206)), C0, u32::make(58345)), (match C0 { p9 @ 47..=86 => [0b1001100i64, 8i64, (((5i64 & 4611686018427387903) - (-7220278744528320990i64 & 4611686018427387903)) % ((900429647708600967i64 & 4_611_686_018_427_387_903) + 1))], 0xffu32 | 3140685531 | 3377176031 | 3_630_988_753u32 => [95i64, -6377403323218787440i64, 1374730637815657876i64], _ => pick::<[i64; 3]>((match C0 { 0..3 => true, _ => false }), [-1i64; 3], [1664313168395242424i64; 3]) }), u64::make(41551), &D0 { id: 45, v: ((match C0 { 0x50 if (C1 == [(((C1[(C0 as usize) % 4] >> (C1[(C0 as usize) % 4] & 31)) & 32767) * (((C1[(C0 as usize) % 4] & 1073741823) - (C1[(C0 as usize) % 4] & 0b111111111111111111111111111111)) & 0b111111111111111)), C1[(C0 as usize) % 4], C1[(C0 as usize) % 4], C1[(C0 as usize) % 4]]) => C1[(C0 as usize) % 4], 1u32..=33554432 if ({ let b11: i32 = (pick::<f32>(true, -89.852f32, (97.475f32 % 90.651f32)) as i32); (b11 ^ first(&C1[..], C1[(C0 as usize) % 4])) } != { let b12: i32 = C1[(C0 as usize) % 4]; (b12 ^ C1[3]) }) => first(&C1[..], 0x61i32), 0 => C1[(C0 as usize) % 4], _ => C1[(C0 as usize) % 4] }) >> (126i8 & 31)) })) }), &[65u16, 32_699u16, pick(false, 22014u16, ((89u16 << ({ let b14: u16 = 37150u16; (b14 ^ 54u16) } & 15)) & 31717u16))], &Some(D0 { id: 46, v: ((((((m1[(C0 as usize) % 3].f0.b as i32) & 0x3fffffff) - (241509792 & 1073741823)) << ((if (-1258756108i32 > (C1[(C0 as usize) % 4] >> (18_446_744_073_709_551_615u64 & 31))) { C0 } else { (C0 << (0b111100011111011i16 & 31)) }) & 31)) & 1_073_741_823) + (C1[(C0 as usize) % 4] & 1073741823)) })); 3]) { C1[(C0 as usize) % 4] } else { C1[(C0 as usize) % 4] }), (if (false ^ (0x0u8 != 129)) { f3([E0::V1(C1[(C0 as usize) % 4]); 5], [C1[1], C1[(C0 as usize) % 4], (-(-940063266i32 >> 1)), f3([E0::V1(((C1[(C0 as usize) % 4] & 32767) * (14 & 32767))); 5], [-14i32, C1[(C0 as usize) % 4], (((((if true { 52_444u16 } else { 8193u16 }) & 32767) + ({ let b15: u16 = 21u16; (b15 ^ 0x6990u16) } & 32767)) as i32) / ((C1[(C0 as usize) % 4] & 1073741823) + 1)), f3([pick::<E0>(((-8i8 > pick::<i8>(false, 61i8, 20i8)) != (first(&C1[..], C1[(C0 as usize) % 4]) >= pick::<i32>(false, -1365947908i32, C1[(C0 as usize) % 4]))), E0::V1(((C1[(C0 as usize) % 4] & 1073741823) + ({ let b16: i32 = C1[(C0 as usize) % 4]; (b16 ^ C1[(C0 as usize) % 4]) } & 1073741823))), E0::V1(C1[3])), (if (-3i16 < m1[(C0 as usize) % 3].f3) { E0::V0 { x0: ((m1[(C0 as usize) % 3].f3 | m1[0].f3) & (((m1[(C0 as usize) % 3].f1 as i16) & 127) * (i16::make(13600) & 127i16))), x1: '\0' } } else { E0::V1(pick(false, 889_057_921i32, ((C1[3] & 32767) * (524288i32 & 32767)))) }), E0::V1(((C1[(C0 as usize) % 4] & 1073741823) - (23 & 1073741823))), E0::V0 { x0: m1[(C0 as usize) % 3].f3, x1: 'a' }, (match C0 { 64u32 | 80u32 | 689191824 | 3180848115 => E0::V0 { x0: ((m1[(C0 as usize) % 3].f3 & 16383) + (m1[2].f3 & 16383)), x1: '\u{7f}' }, w17 => E0::V1(C1[(C0 as usize) % 4]) })], (match C0 { 8193 => [((f3([E0::V0 { x0: (m1[(C0 as usize) % 3].f1 as i16), x1: (u8::make(40616) as char) }, pick((2626550622880095412u64 < (5326673611355098603 << (1i64 & 63))), pick(((17u8 as f32) < m1[(C0 as usize) % 3].f0.a), E0::V0 { x0: ((m1[1].f3 & m1[(C0 as usize) % 3].f3) | i16::make(56930)), x1: 'a' }, (if (0x6ab2u16 < 21601) { E0::V1(first(&C1[..], -883900954i32)) } else { E0::V0 { x0: m1[(C0 as usize) % 3].f3, x1: '0' } })), E0::V0 { x0: (pick::<i16>(false, i16::make(56847), ((m1[(C0 as usize) % 3].f3 & 16383) - (((70i16 & 16383) + (3i16 & 16_383)) & 16383))) | (0x33u32 as i16)), x1: (if (m1[(C0 as usize) % 3].f1 <= (m1[(C0 as usize) % 3].f1 + pick::<f64>(false, m1[(C0 as usize) % 3].f1, m1[(C0 as usize) % 3].f1))) { pick::<char>((match C0 { 65u32..=92 => true, _ => false }), '\u{7f}', '\u{3bb}') } else { '_' }) }), E0::V1(((-14 & 1073741823) + (C1[(C0 as usize) % 4] & 1073741823))), E0::V0 { x0: pick::<i16>((u64::make(75483) > 0xa3ccbbd93cf63ff), (m1[(C0 as usize) % 3].f3 << (m1[(C0 as usize) % 3].f3 & 15)), m1[1].f3), x1: (0xf2u8 as char) }, E0::V0 { x0: 25i16, x1: '~' }], [i32::make(17909), C1[(C0 as usize) % 4], first(&C1[..], ((if (-8i64 < 76) { C1[(C0 as usize) % 4] } else { 53i32 }) | (C1[1] / ((C1[1] & 1_073_741_823i32) + 1)))), (-(C1[0] >> 1)), -4i32], &[((((31usize & 32_767) * (26usize & 32767)) & 2147483647) + ((pick::<usize>((m1 != m1), 4078622465usize, 1357727547usize) | pick::<usize>((C1 == C1), usize::make(53836), 4294967294usize)) & 2147483647))], (C0 & pick((m1 != m1), C0, 2749813979u32)), [63i64, 75i64, (match C0 { 126320627 => 49i64, _ => -1i64 })], ((38u16 > (((pick(false, 87u16, 2u16) | 32768) - (u16::make(49979) & 32767)) & 19929)) as u64), &D0 { id: 47, v: (C1[(C0 as usize) % 4] / (({ let b19: i32 = C1[(C0 as usize) % 4]; (b19 ^ (f3([E0::V1(((C1[3] & 1073741823) + (C1[(C0 as usize) % 4] & 1_073_741_823))), E0::V0 { x0: ((!m1[1].f3) | ((m1[1].f3 & 127) * (((C1[(C0 as usize) % 4] & 5i32) as i16) & 127))), x1: (48u8 as char) }, E0::V0 { x0: m1[0].f3, x1: 'a' }, pick((!(91i64 != build::<u8>(463))), E0::V0 { x0: 267, x1: (((0x24u8 & 7) * (70u8 & 7)) as char) }, E0::V0 { x0: m1[(C0 as usize) % 3].f3, x1: '0' }), E0::V1((match C0 { 3_013_381_647 => (C1[(C0 as usize) % 4] ^ C1[(C0 as usize) % 4]), 0b0u32..87 if (0xd14ba79986af61a3u64 >= u64::make(74062)) => 1759900669i32, w20 => i32::make(17894) }))], [((-((mul_i64(-1724634445647780942i64, -370398534394403458i64) as i32) >> 1)) | pick::<i32>((C1 == pick::<[i32; 4]>(true, C1, C1)), pick(false, (1_818_454_280i32 & C1[(C0 as usize) % 4]), C1[(C0 as usize) % 4]), 0b1010i32)); 5], &[(pick(((2692271251usize % (4294967294usize | 1)) != 1_005_062_124), pick((!false), m1[(C0 as usize) % 3].f0.b, m1[(C0 as usize) % 3].f0.a), m1[(C0 as usize) % 3].f0.a) as usize), (C0 as usize)], C0, (if (99i64 <= 0x5) { pick((((0x801i16 & 0x3fff) - (i16::make(42650) & 16383)) > (if (m1[(C0 as usize) % 3].f0.a <= m1[(C0 as usize) % 3].f0.a) { (m1[(C0 as usize) % 3].f3 % ((m1[1].f3 & 16383) + 1)) } else { (39i8 as i16) })), [-4136633037861955335i64, Val::val(&C0), 651_077_917_508_396_317i64], [16777216i64, -14i64, -5234015594591315337i64]) } else { [mul_i64(-4_721_420_467_232_381_542i64, 8343340188718127911i64); 3] }), (7u16 as u64), &D0 { id: 48, v: { let b21: i32 = { let b22: i32 = ((C1[2] & 1073741823) + (((3_772_775_442_104_873_243i64 << (-1728466653i32 & 63)) as i32) & 1073741823)); (b22 ^ (((C0 & 32767) * ((88u32 ^ C0) & 32767)) as i32)) }; (b21 ^ first(&C1[..], (div_i32(C1[(C0 as usize) % 4], ((C1[(C0 as usize) % 4] & 1073741823) - (C1[(C0 as usize) % 4] & 1073741823))) ^ C1[1]))) } }) >> (((20754i16 | 511i16) >> (usize::make(97107) & 15)) & 31))) } & 1073741823) + 1)) }) & 1073741823) + ((C1[(C0 as usize) % 4] / ((C1[(C0 as usize) % 4] & 1_073_741_823) + 1)) & 1073741823)), C1[(C0 as usize) % 4], (1935901726i32 | 1_537_264_140i32), C1[(C0 as usize) % 4], (-(C1[(C0 as usize) % 4] >> 1))], _ => [C1[(C0 as usize) % 4], pick((180u8 <= ((33 | 128u8) - (75 & 127))), 0x2ai32, C1[0]), i32::MAX, (!(div_i32(C1[(C0 as usize) % 4], (C1[(C0 as usize) % 4] ^ -1784623230i32)) | { let b23: i32 = (C1[(C0 as usize) % 4] & C1[(C0 as usize) % 4]); (b23 ^ C1[(C0 as usize) % 4]) })), (pick((62908u16 > ((41 | 32_768) - (12156 & 32767))), C1[(C0 as usize) % 4], (C1[(C0 as usize) % 4] % ((-1586640856i32 & 1_073_741_823i32) + 1))) >> (((257u16 / ((2usize as u16) | 1)) as u32) & 31))] }), &[67usize, 35usize], (C0 & 1123430144), [((2005746438364743433i64 & 4611686018427387903) + (789930197670149308i64 & 0x3fffffffffffffff)), ((C0.val() & 4611686018427387903i64) - (2866649587626372423i64 & 4611686018427387903)), (((3285258971677395141i64 << (C1[(C0 as usize) % 4] & 63)) & 4611686018427387903) + (98i64 & 4611686018427387903))], 16_325_643_293_034_417_365, &D0 { id: 49, v: (56u8 as i32) }), C1[2]], &[32usize, 3025222483usize, 48usize], C0, [((total(&m1[..]) & 4_611_686_018_427_387_903i64) + (-5_230_444_432_625_613_184i64 & 4611686018427387903)); 3], (m1[(C0 as usize) % 3].f1 as u64), &D0 { id: 50, v: C1[(C0 as usize) % 4] }), (C1[(C0 as usize) % 4] >> (pick::<isize>(((match C0 { 0x22 => true, _ => false }) & (C1 != C1)), { let b25: isize = ((865_781_680isize & 1073741823) + (0x19isize & 1073741823)); (b25 ^ -969091243isize) }, { let b26: isize = (-(-1573809947isize >> 1)); (b26 ^ pick(true, 94isize, -1152222685isize)) }) & 31))], &[84173165usize], ((((22 & 32767) * (3518682954 & 32767)) & 2147483647u32) + (C0 & 2147483647)), [build::<u8>(923); 3], (254u8 as u64), &D0 { id: 51, v: C1[(C0 as usize) % 4] }) } else { (pick((!false), (99i8 as i32), (match C0 { p27 @ 110503112..=1583247307 => C1[1], 13..=2_607_372_826 => C1[(C0 as usize) % 4], p28 @ 50..=1883682796 => C1[(C0 as usize) % 4], 75 | 1371470941 => -1i32, w29 => C1[(C0 as usize) % 4] })) & 0x19i32) }), C1[3]], &[((1073741825usize & 2147483647) + ((((match C0 { p30 @ 91..=0x454b1428 => 78usize, 2047 => 993313288usize, p31 @ 55..=8388607 => 152266246usize, w32 => 134217728usize }) & 32767usize) * (((2_195_677_033usize | 2147483648) - (65usize & 2147483647)) & 32767)) & 2147483647)), (2658614014usize | ((81usize & 2147483647usize) + ((4294967294usize >> (C0 & 31)) & 2147483647))), div_usize(0b11001110000100001011000000110010usize, usize::make(32845))], C0, [54i64, (((-(((43i64 & 4_611_686_018_427_387_903) - (90i64 & 4611686018427387903)) >> 1)) & 4611686018427387903) - (262144i64 & 4_611_686_018_427_387_903)), 67i64], (12274617314103924568 & 14806617169878798673), &D0 { id: 52, v: ((C1[2] & 32767) * (C1[(C0 as usize) % 4] & 32767)) })));
}
