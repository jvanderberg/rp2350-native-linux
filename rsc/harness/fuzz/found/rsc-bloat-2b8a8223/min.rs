struct S0 {
    f0: f64,
    f1: (i32, i8, f64),
    f2: [usize; 2],
    f3: u32,
    f4: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
struct S1 {
    f0: u32,
    f1: i8,
    f2: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
struct S2 {
    f0: u16,
    f1: Option<i32>,
}
#[derive(Clone, Copy, Debug, PartialOrd, Ord, Default)]
struct S3 {
    f0: usize,
    f1: i16,
    f2: Option<i16>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum E0 {
    #[default] V0,
}
struct D1 {
    id: u32,
    v: i32,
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
    fn get(&self, first: bool) -> T {
        if first { self.a } else { self.b }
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
impl Val for bool {
    fn val(&self) -> i64 {
        if *self { 1 } else { 0 }
    }
}
fn total<T: Val>(xs: &[T]) -> i64 {
    let mut s = 0;
    s
}
fn both<A: Val, B: Val>(a: &A, b: &B) -> i64 {
    a.val() + b.twice()
}
trait Make {
    fn make(n: u32) -> Self;
}
impl Val for i8 {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
    }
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
impl Val for i64 {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
    }
}
impl Make for i64 {
    fn make(n: u32) -> i64 {
        n as i64
    }
}
impl Val for isize {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
    }
}
impl Make for isize {
    fn make(n: u32) -> isize {
        n as isize
    }
}
impl Make for u16 {
    fn make(n: u32) -> u16 {
        n as u16
    }
}
impl Val for u64 {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
    }
}
impl Make for u64 {
    fn make(n: u32) -> u64 {
        n as u64
    }
}
impl Val for usize {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
    }
}
impl Make for usize {
    fn make(n: u32) -> usize {
        n as usize
    }
}
impl Val for S3 {
    fn val(&self) -> i64 {
        self.f0.val() + self.f1.val()
    }
}
impl PartialEq for S0 {
    fn eq(&self, other: &Self) -> bool {
        self.f0 == other.f0 && self.f1 == other.f1 && self.f2 == other.f2 && self.f3 == other.f3
    }
}
impl PartialEq for S3 {
    fn eq(&self, other: &Self) -> bool {
        self.f0 == other.f0 && self.f1 == other.f1
    }
}
impl Eq for S3 {}
fn differ<T: Eq>(a: &T, b: &T) -> bool {
    a != b
}
use std::cmp::Ordering;
fn largest<T: PartialOrd + Copy>(a: T, b: T) -> T {
    if a > b { a } else { b }
}
fn largest_of<T: PartialOrd + Copy>(xs: &[T]) -> T {
    let mut m = xs[0];
    m
}
fn less<T: PartialOrd>(a: &T, b: &T) -> bool {
    a < b
}
fn order<T: Ord>(a: &T, b: &T) -> i32 {
    match a.cmp(b) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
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
impl From<u32> for S1 {
    fn from(x: u32) -> S1 {
        S1 { f0: x, f1: 0b1111110i8, f2: 10_835_176_348_086_819_036u64 }
    }
}
const C0: [u16; 30] = [13u16; 30];
impl S2 {
    const K1: u32 = 0b11001001100001000001110101100011u32;
}
impl S3 {
    const K2: i64 = 4_236_604_281_742_462_532;
}
fn add_i64(a: i64, b: i64) -> i64 {
    if (b > 0 && a > i64::MAX - b) || (b < 0 && a < i64::MIN - b) { a } else { a + b }
}
fn div_i64(a: i64, b: i64) -> i64 {
    if b == 0 || (a == i64::MIN && b == -1) { a } else { a / b }
}
fn mul_i32(a: i32, b: i32) -> i32 {
    let p = a as i64 * b as i64;
    if p > i32::MAX as i64 || p < i32::MIN as i64 { a } else { a * b }
}
fn mul_u32(a: u32, b: u32) -> u32 {
    let p = a as u64 * b as u64;
    if p > u32::MAX as u64 || p < u32::MIN as u64 { a } else { a * b }
}
fn sub_u32(a: u32, b: u32) -> u32 {
    if a < b { b - a } else { a - b }
}
fn f1(a0: &mut Pair<Pair<i64>>, a1: &i32, a2: i32, a3: f32, mut a4: D1, a5: &[bool], a6: &S3, a7: &[u64], mut a8: Vec<u32>) -> D1 {
    D1 { id: 8, v: mul_i32({ let b111: i32 = a2; b111 }, (match a2 { -2147483648 | -1191361796 | 257 => *a1, _ => *a1 })) }
}
fn f4(a0: &mut [f64], mut a1: E0, a2: Option<Result<u64, i32>>) -> u64 {
    let mut k11: u32 = 0;
    let v53: S1 = (sub_u32(k11, k11)).into();
    ('b62: { if (S2::K1 >= k11) { break 'b62 <u64 as Make>::make(v53.f0); } <u64 as Make>::make(v53.f0) })
}
fn main() {
    let mut m1: S2 = S2 { f0: C0[(S2::K1 as usize) % 30], f1: Some(64i32) };
    let mut m2: [S1; 3] = [S1 { f0: S2::K1, f1: -1, f2: 0x1c }, S1 { f0: S2::K1, f1: 58, f2: 0x7a1d312c16c8bb8 }, S1 { f2: pick::<u64>(matches!(S3::K2, 45), 13_875_774_263_809_668_741u64, 0x1u64), ..Default::default() }];
    let v8: isize = pick::<isize>(m2.partial_cmp(&(if (15u64 <= m2[(S3::K2 as usize) % 3].f2) { [m2[(S2::K1 as usize) % 3], m2[0], m2[(S3::K2 as usize) % 3]] } else { [S1::from(m2[2].f0); 3] })).is_none(), (-1), (conv_err(((m1 >= pick((29.526f64 >= 48.425), S2::default(), m1)) as i32)) as isize));
    let mut m10: Pair<Pair<i64>> = Pair::new(Pair::new({ let b11: i64 = S3::K2; b11 }, S3::K2), pick::<Pair<i64>>((match S2::K1 { 15 | 37 | 2803624204 => true, _ => false }), Pair { a: S3::K2, b: S3::K2 }, ('b12: { if (1i8 > 0) { break 'b12 Pair::new(S3::K2, S3::K2); } Pair::new(S3::K2, S3::K2) })));
    let mut m13: i32 = 0x3fffffff;
    let mut m19: [bool; 4] = [true, false, false, false];
    let mut m20: S3 = S3 { f0: usize::make(94948), f1: 16383, f2: None };
    let mut m22: [u64; 4] = [(if (!matches!(m13, i32::MIN..-1 if S3::K2.cmp(&(!m10.a.b)).reverse().is_le())) { m2[(S3::K2 as usize) % 3].f2 } else { m2[(m13 as usize) % 3].f2 }); 4];
    let r26: D1 = f1(&mut m10, &m13, m13, 988172.6f32, D1 { id: 22, v: -1073741825 }, &m19, &m20, &[('b25: { if (pick((539927252i32 <= m13), m13, pick(false, m13, m13)) >= pick(false, m13, i32::from(m20.f1))) { break 'b25 m2[(v8 as usize) % 3].f2; } m22[(m13 as usize) % 4] }), first(&m22[..], 9223372036854775807)], vec![(<u64 as Make>::make(83487) as u32), 2235893690u32]);
    let mut m27: Pair<Pair<i64>> = Pair { a: m10.a, b: (match S3::K2 { _ => ('b28: { if m19[3] { break 'b28 m10.b; } m10.a }) }) };
    let mut m29: i32 = m13;
    let mut m30: [u64; 5] = [9_223_372_036_854_775_807, m2[2].f2, m22[(S2::K1 as usize) % 4], m2[(v8 as usize) % 3].f2, m2[(m13 as usize) % 3].f2];
    let r32: D1 = f1(&mut m10, &m13, m29, pick(v8.cmp(&pick((79i64 <= m27.b.b), <isize as Make>::make(45202), v8)).reverse().is_ge(), (match S3::K2 { 20 => (-72.745f32), p31 => 97.759f32 }), pick(m13.cmp(&m13).reverse().is_le(), (pick::<isize>((-7546031341199967040i64 > m27.a.b), v8, -2_147_483_648isize) as f32), pick::<f32>((m20.f0 == m20.f0), 4294967296.0f32, pick((67i64 == 0), (C0[(v8 as usize) % 30] as f32), largest(506974.63f32, -68.119f32))))), r26, &m19[0..1], &m20, &m22[2..4], vec![(S3::K2 as u32); 5]);
    let mut m33: S0 = S0 { f0: (-(73u8 as f64)), f1: ('b34: { if less(&m13, &m13) { break 'b34 (m29, m2[2].f1, 503330.21f64); } (91i32, 0b1101i8, 4294967296.0f64) }), f2: [m20.f0; 2], f3: r32.id, f4: m2[2].f0 };
    let mut m36: f32 = 46.618;
    let mut m38: [u32; 4] = [1301500054u32; 4];
    let mut m39: [f32; 4] = [m36, m36, m36, largest(m36, m36)];
    let mut m40: [u8; 1] = [24u8; 1];
    let mut m41: S0 = S0 { f0: largest(pick((r32.id == 0), (-818523.0467f64), m33.f1.2), m33.f0), f1: m33.f1, f3: mul_u32(2u32, 3316649090u32), f4: 15, ..m33 };
    let mut m44: [f32; 6] = [m39[(m13 as usize) % 4], (m39[(m13 as usize) % 4] % -46.125f32), (match m29 { 2 => ((m39[(m13 as usize) % 4] - 50.117f32) + largest(m39[0], m36)), p45 @ -1332296807..=41 if ('\u{1F600}' != '_') => m36, 308183658 => m36, 0x4723411c => (m40[(v8 as usize) % 1] as f32), _ => (m36 * first(&m39[..], -51.401f32)) }), (m36 + ('b47: { if ((-683_329_288_174_838_269i64 != m27.b.b) >= false) { break 'b47 pick((0u16 != m1.f0), 276536.0182f32, largest(m36, m36)); } pick((m20.f1 == -18_944), (if m19[(m29 as usize) % 4] { 1.12e23f32 } else { m36 }), m39[(S2::K1 as usize) % 4]) })), (first(&m39[..], m36) * first(&m39[..], ((if m19[(S2::K1 as usize) % 4] { m36 } else { m36 }) * (9.18e-27f32 % m36)))), (-99.694f32 * first(&m39[..], (m36 + 997786.23f32)))];
    let mut m48: [u8; 5] = [(m40[0]).clamp(5u8, 6u8); 5];
    let mut m49: [[u16; 6]; 2] = [[2u16; 6], pick(matches!(m13, -15 | 1 | 32i32 | 1233544974), [C0[(m13 as usize) % 30], 1, { let b51: u16 = C0[(m13 as usize) % 30]; b51 }, 23_834u16, std::cmp::max(C0[(S2::K1 as usize) % 30], m1.f0), 128u16], [127, 0x7332u16, 48u16, m1.f0, ('b52: { if (m13.partial_cmp(&(-1)) != Some(Ordering::Less)) { break 'b52 C0[(S2::K1 as usize) % 30]; } u16::make(r32.id) }), m1.f0])];
    let mut m53: Option<f32> = Some(-234461.32f32);
    let mut m54: [[u64; 2]; 1] = [[9223372036854775807; 2]];
    let mut m55: i8 = m33.f1.1;
    let mut m58: [i64; 5] = [m27.a.b, S3::K2, m10.a.a, i64::make(r32.id), m10.b.a];
    let mut m59: [[u16; 6]; 6] = [m49[(S2::K1 as usize) % 2]; 6];
    let mut m60: [[u64; 2]; 6] = [m54[0], m54[(m55 as usize) % 1], m54[(m55 as usize) % 1], first(&m54[..], (match m53 { _ if (r32.v != r32.v) => m54[(m55 as usize) % 1], Some(p61) => [('b63: { if false { break 'b63 m54[0][(m55 as usize) % 2]; } 0x8000000000000000u64 }), ('b64: { if (m48[(m29 as usize) % 5] == m48[(S3::K2 as usize) % 5]) { break 'b64 m54[(S3::K2 as usize) % 1][(S3::K2 as usize) % 2]; } m2[(m29 as usize) % 3].f2 })], _ => m54[(S2::K1 as usize) % 1] })), m54[(v8 as usize) % 1], m54[(S3::K2 as usize) % 1]];
    let mut m65: i8 = m41.f1.1;
    let mut m66: [i64; 3] = [total(&m19[..]); 3];
    let mut m67: [f64; 3] = [m41.f0; 3];
    let r68: u64 = f4(&mut m67, E0::V0, Some(Ok((conv_err(<i32 as Make>::make(68614)) as u64))));
    let mut m69: [f64; 5] = [largest(-55.639f64, (match S2::K1 { p70 => pick::<f64>(m19[(v8 as usize) % 4], m41.f1.2, m67[(p70 as usize) % 3]) })), m67[1], first(&m67[..], (match S2::K1 { p71 @ 0b1..=76u32 => -50.20f64, 2_178_167_459 => -895387.178f64, 2563159597 => m67[2], 13..44 => m41.f1.2, _ => m33.f0 })), (pick::<u8>((match m13 { -2_147_483_648 | -1996897902 | 2147483647 => true, _ => false }), 78u8, m40[(m55 as usize) % 1]) as f64), m41.f1.2];
    let r75: u64 = f4(&mut m69[3..5], (match m65 { 75..115 if ((if (0b100000000000000000000000000000i32 > m29) { m41.f1.1 } else { 1 }) > (!m33.f1.1)) => E0::V0, -63 => pick((largest(m41.f2[(S3::K2 as usize) % 2], 1395751661usize) <= m20.f0), E0::V0, E0::V0), 12 => E0::V0, _ => E0::V0 }), pick((m38[(m55 as usize) % 4] != m33.f4), None, Some(Ok(9223372036854775807u64))));
            match r68 {
                0..0x1bu64 if (m49.partial_cmp(&[('b81: { if differ(&m22, &[m30[3], pick::<u64>(v8.cmp(&(v8 % 1isize)).is_eq(), (((m19[1] as u64) | 9223372036854775808) - (r68 & 9223372036854775807)), 0xacc46cb7fdaf4281u64), (match r75 { 18_014_398_509_481_984 if (!((largest((m41.f1.2 * m41.f0), m41.f0) % m41.f0) < pick::<f64>(less(&m13, &m13), (m41.f1.2 + m41.f1.2), (m55 as f64)))) => 16_071_313_207_831_569_339u64, 8 | 8_275_903_656_147_573_795 | 11026394547091840901 => largest_of(&m22), 1..=5292701740845100555u64 if m27.cmp(&Pair { a: (if (!matches!(m13, -364081546..=28)) { m27.get((!(m19[(m65 as usize) % 4] ^ m19[1]))) } else { (match S2::K1 { 24 | 0b10001000011011010100010011110111 => m10.a, 15 | 31 | 3740935981 if false => (if m19[(r68 as usize) % 4] { Pair { a: 9223372036854775806i64, b: m27.b.b } } else { Pair::new(both(&v8, &m20), ((m27.b.a & 2147483647i64) * (S3::K2 & 2147483647))) }), 45u32 if ((m55 % 0x9i8) == 0) => m27.b, 41 | 75 | 1631127609u32 if (m19[1] == (m19[0] >= ((-(m48[(m65 as usize) % 5] as f64)) < m33.f0))) => Pair { a: ((m27.b.a & 2147483647i64) * (m27.a.b & 2_147_483_647)), b: total(&m30[..]) }, w82 => m27.a }) }), b: Pair { a: (&m55).val(), b: 57i64 } }).reverse().is_eq() => 0b0u64, 85u64 | 88 | 13_338_091_365_247_449_970 | 15789302873241731114 if (order(&m59, &m59) == 0) => (m27.a.a as u64), 0x0 | 0x782e63b23e45d6c4 if (((match v8 { -2 | 73 | 529766515 if (pick((pick((m22[(r68 as usize) % 4] >= 74u64), (m48[(m29 as usize) % 5] as f64), 149584.68f64) <= pick(less(&m27, &Pair::new((match m53 { Some(_) => m27.b, Some(p83) if (div_i64(add_i64(i64::from((if false { m20.f1 } else { m20.f1 })), 27i64), m27.b.b) <= m27.a.b) => m27.a, _ => (match v8 { 1 | 427814818 => m10.b, -1568272326..=-12isize => Pair { a: pick::<i64>((m19 == m19), (m10.a.a >> (2_455_654_771usize & 63)), ((48179u16 as i64) | (m27.b.a ^ m10.a.b))), b: first(&m66[..], (conv_err(m29) as i64)) }, -2147483647..=100isize if m19[(S2::K1 as usize) % 4] => m27.b, p85 @ 51..=4194304 if (6_213_057_241_672_538_606i64 == (conv_err((match v8 { p86 if (m20.f1 <= m20.f1) => m29, -1 | 0x38c6ccf5 => m13, w87 => m33.f1.0 })) as i64)) => Pair { a: ((((m10.a.b & 2147483647) * (m58[2] & 2147483647)) & 4611686018427387903) - (total(&m58[..]) & 4611686018427387903)), b: (conv_err((!((i32::make(88040) & 32767i32) * (m13 & 32767i32)))) as i64) }, _ => m10.b }) }), ('b89: { if (v8 <= v8) { break 'b89 ('b90: { if (!(true && m19[(v8 as usize) % 4])) { break 'b90 m27.a; } m27.b }); } pick::<Pair<i64>>((m44 == m44), m27.b, Pair { a: ((-(m27.a.b >> 1)) & 4611686018427387903i64), b: pick((m20 != S3::default()), m27.a.a, first(&m58[..], <i64 as Make>::make(78427))) }) }))), m69[2], (m41.f0 * m33.f0))), m20.f0, <usize as From<u16>>::from(m59[4][3])) > m41.f2[(m55 as usize) % 2]) => (m33.f0 / m41.f0), w92 => first(&m67[..], m33.f1.2) }) as i16) == (if (r68.cmp(&pick::<u64>((m20.f1 == m20.f1), pick::<u64>(false, m22[3], r68), (if m19[2] { m60[3][(r68 as usize) % 2] } else { r75 }))) == Ordering::Less) { ((m20.f1 & 16383) - (30i16 & 16383)) } else { (-(i16::make(61684) >> 1)) })) => r68, w93 => u64::make(88931) }), 50u64]) { break 'b81 [(if (m19[(S2::K1 as usize) % 4] > m19[3]) { (match (('b94: { if (m19 != m19) { break 'b94 <u16 as Make>::make(69496); } ((m1.f0 & 32767) + (42_623u16 & 32767u16)) })).cmp(&C0[(m29 as usize) % 30]) { Ordering::Less => largest_of(&C0), Ordering::Equal => 19327u16, Ordering::Greater => 92u16 }) } else { 65_534u16 }), <u16 as Make>::make(79182), m1.f0, 40466u16, first(&C0[..], C0[(m29 as usize) % 30]), ('b95: { if (m38 >= m38) { break 'b95 first(&C0[..], ((m59[(S2::K1 as usize) % 6][(m13 as usize) % 6] | m59[5][(r75 as usize) % 6]) | ((C0[(r75 as usize) % 30] & 32767u16) + (5u16 & 32767)))); } C0[7] })]; } (if (m29.partial_cmp(&(m33.f1.0).clamp(-63219253i32, 68_214_562i32)) == Some(Ordering::Less)) { ('b96: { if (m19[0] > m19[0]) { break 'b96 first(&m59[..], [m1.f0; 6]); } (if m19[(r75 as usize) % 4] { m49[(v8 as usize) % 2] } else { m49[(S2::K1 as usize) % 2] }) }) } else { m49[(m55 as usize) % 2] }) }); 2]) == Some(Ordering::Greater)) => {
                }
                22u64 if (m33 != m33) => {
                }
                _ => {}
            }
}
