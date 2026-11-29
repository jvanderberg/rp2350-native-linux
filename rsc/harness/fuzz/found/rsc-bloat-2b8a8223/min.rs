struct S2 {
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum E1 {
    V0 { x0: i16, x1: i8 },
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
fn apply<T, U>(f: fn(T) -> U, x: T) -> U {
    f(x)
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
fn both<A: Val, B: Val>(a: &A, b: &B) -> i64 {
    a.val() + b.twice()
}
trait Make {
    fn make(n: u32) -> Self;
}
fn build<T: Make + Val>(n: u32) -> i64 {
    T::make(n).val() + T::make(n).twice()
}
impl Make for i8 {
    fn make(n: u32) -> i8 {
        n as i8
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
impl Make for i64 {
    fn make(n: u32) -> i64 {
        n as i64
    }
}
impl Make for isize {
    fn make(n: u32) -> isize {
        n as isize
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
impl Make for usize {
    fn make(n: u32) -> usize {
        n as usize
    }
}
use std::cmp::Ordering;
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
static G0: u32 = 349_438_032;
const C1: [u64; 37] = [17_121_665_169_500_881_784u64; 37];
impl S2 {
    const K2: i16 = i16::MAX;
}
fn add_i8(a: i8, b: i8) -> i8 {
    if (b > 0 && a > i8::MAX - b) || (b < 0 && a < i8::MIN - b) { a } else { a + b }
}
fn add_u64(a: u64, b: u64) -> u64 {
    if a > u64::MAX - b { a } else { a + b }
}
fn div_i32(a: i32, b: i32) -> i32 {
    if b == 0 || (a == i32::MIN && b == -1) { a } else { a / b }
}
fn div_i8(a: i8, b: i8) -> i8 {
    if b == 0 || (a == i8::MIN && b == -1) { a } else { a / b }
}
fn sub_i8(a: i8, b: i8) -> i8 {
    if (b < 0 && a > i8::MAX + b) || (b > 0 && a < i8::MIN + b) { a } else { a - b }
}
fn f0(mut a0: (Pair<i16>,), a1: (Pair<i64>, Pair<i32>, i8), mut a2: E1) -> Pair<i32> {
    a1.1
}
fn f2(a0: ((u8, i32, i32), Option<i16>, Pair<i8>)) -> E1 {
    let v17: i16 = i16::make(54961);
    let mut v28: String = String::from("hello");
    let mut v32: u64 = (v28.len() as u64);
    E1::V0 { x0: S2::K2, x1: ('b35: { if v32.cmp(&first(&C1[..], C1[(v17 as usize) % 37])).is_le() { break 'b35 (-1); } 81i8 }) }
}
fn main() {
    let r18: Pair<i32> = f0((pick((order(&G0, &(match S2::K2 { -24_025i16..-24_004 => G0, _ => G0 })) > 0), Pair { a: (S2::K2 & (i16::from((0b1000111i8 % 2i8)) / -4i16)), b: S2::K2 }, Pair { a: (<i16 as Make>::make(12219) ^ ('b1: { if (C1[(S2::K2 as usize) % 37] != pick(true, 37u64, 0x4663b87374a7c20du64)) { break 'b1 S2::K2; } S2::K2 })), b: (((if (pick::<i32>(false, 16i32, -1322216037i32) <= pick(true, 32i32, 59i32)) { S2::K2 } else { S2::K2 }) & 16383) + (S2::K2 & 0x3fffi16)) }),), (Pair::new((-(18i64 >> 1)), ((57i64 & 0x3fffffffffffffff) + (0x35i64 & 4611686018427387903))), f0(((match G0 { 6 | 128 | 65536 | 1_347_879_275 if matches!(S2::K2, i16::MIN..32281) => Pair::new(((((S2::K2 & 127) * (65i16 & 127)) & 16383) - ((!S2::K2) & 0x3fff)), S2::K2), 0xe14777a8 if (G0 <= <u32 as Make>::make(60481)) => Pair { a: ((S2::K2 & 127) * ((!0x42i16) & 127)), b: (S2::K2 & S2::K2) }, _ => Pair::new(<i16 as Make>::make(59037), ((((1_637_072_168_425_078_169u64 / 16777216u64) & 256u64) != 18446744073709551614u64) as i16)) }),), pick((S2::K2.partial_cmp(&((S2::K2 >> 1) / -1i16)) == Some(Ordering::Equal)), (match G0 { 0..0xfc5dd9f4 if false => (Pair::new((0x0i64 << ((45u8 | 7u8) & 63)), 62i64), Pair { a: <i32 as Make>::make(47253), b: 0b111111i32 }, -42i8), _ => ((match G0 { 4013729413 => (if true { Pair::new((('b6: { if (C1 < [u64::make(33495); 37]) { break 'b6 0x3ei64; } (pick(false, false, true) as i64) }) << (4058902883720764198i64 & 63)), both(&G0, &G0)) } else { Pair { a: ((conv_err((((-1330871675i32 & 32767) * (-2119729808i32 & 32767))).min(8i32)) as i64) << ((43u16 | ('b7: { if (6_160_458_751_947_558_718i64 >= -6_718_519_038_913_529_086i64) { break 'b7 (0x17u16 ^ 7124u16); } pick(false, 13u16, 9923u16) })) & 63)), b: Val::val(&S2::K2) } }), 87 => Pair { a: <i64 as Make>::make(55994), b: (if (order(&G0, &u32::from((conv_err(-1031645226i32) as u8))) > 0) { ('b8: { if (true < true) { break 'b8 -369795125830897097i64; } 0b1100001i64 }) } else { -8589934592i64 }) }, p4 @ 2337184048..=4119659239 => (match p4 { 97 if (isize::MIN > 1017868931) => Pair { a: 49i64, b: ((-367817513253927230i64 & 4611686018427387903) + ((conv_err((((i32::MIN & 32_767i32) * (0b1011101101000111110000100001101i32 & 32767)) & pick::<i32>(true, 4i32, 63i32))) as i64) & 4611686018427387903)) }, w9 => Pair::new(4552759066579549364i64, ((((-1984829746821026758i64 / 67108864i64) & 4611686018427387903) + (-5426252867141876849i64 & 4611686018427387903)) ^ build::<u8>(163))) }), 0x0 | 0b111001u32 | u32::MAX => Pair::new(-2i64, (('b10: { if (pick(false, 0x2i32, 51i32) > -16) { break 'b10 87i64; } 15i64 }) << (1u8 & 63))), w5 => Pair::new(-1_216_780_423_217_101_512i64, (-2i64 | (!-88_479_460_231_470_273i64))) }), Pair { a: 2_132_137_612i32, b: (if ((36i32 < 1_055_822_587) && PartialEq::ne(&C1, &[C1[(G0 as usize) % 37]; 37])) { 236_890_080i32 } else { -806_132_580i32 }) }, 24i8) }), pick((G0 <= 79u32), (Pair { a: build::<i32>(707), b: 11i64 }, pick(false, Pair { a: 10i32, b: 5i32 }, f0((Pair::new(S2::K2, (if (match S2::K2 { -59 => true, _ => false }) { (!<i16 as Make>::make(75153)) } else { S2::K2 })),), (Pair { a: ((!-9_223_372_036_854_775_808i64) ^ (-28273385456388643i64 & -6501062881367796181i64)), b: total(&C1[..]) }, ('b11: { if ((!(-5i64 <= 0x38)) ^ ((C1[28] / (5303872827334739579u64 | 1)) == (C1[(S2::K2 as usize) % 37] ^ C1[(G0 as usize) % 37]))) { break 'b11 Pair { a: 31i32, b: -247_508_522i32 }; } Pair::new(30i32, 150_932_408i32) }), -2i8), pick::<E1>((C1 == pick::<[u64; 37]>((!(81isize != -165_937_773isize)), C1, C1)), E1::V0 { x0: (S2::K2 >> (-2048i32 & 15)), x1: i8::make(40133) }, apply(f2, (pick::<(u8, i32, i32)>((C1 == [(match ((match (pick::<i8>((!false), pick::<i8>(false, 49i8, -91i8), 101i8) % i8::MAX) { 0 => ('b12: { if (1usize >= 49) { break 'b12 -1i32; } 2068300182i32 }), _ => 2018165285i32 }) % -2_147_483_648i32) { 0 => 56u64, _ => C1[(G0 as usize) % 37] }); 37]), (32u8, 331_820_868i32, (pick((C1.partial_cmp(&C1) != Some(Ordering::Equal)), 1e10f64, -33.935f64) as i32)), (1u8, (((pick::<i32>((94usize != 1749702454usize), (35i32 % ((-256i32 & 1073741823) + 1)), -19i32) >> (std::cmp::min((0b10100010101011u16 >> (C1[(S2::K2 as usize) % 37] & 15)), 1u16) & 31)) & 1_073_741_823) - ((match G0 { 131_073u32..=0x7ea8b489u32 => -11902822i32, 95..=3_831_492_511 if ({ let b13: u8 = 53u8; (b13 ^ ((30u8 << (84isize & 7)) << (S2::K2 & 7))) } > u8::make(16303)) => 1_230_466_336i32, p14 @ 67..=4216618222u32 if ((-88i8 / ((i8::from(((15u8 as f64) >= 38.210)) & 63) + 1)) != ((0x18i8 & 7) * (-8 & 7))) => -8388609i32, 0u32 | 31 | 0x36e5648b | 1279832884u32 => -2147483648i32, w15 => 285475022i32 }) & 1073741823)), (-1i32 / ((-1247810553i32 & 1073741823) + 1)))), (match S2::K2 { 2..=100 => Some(S2::K2), _ if true => Some(<i16 as From<i8>>::from(('b17: { if ((match S2::K2 { 511i16..513 => true, _ => false }) ^ (0u32 <= G0)) { break 'b17 i8::from(true); } 89i8 }))), p16 => pick((-246815.0f32 >= -1256.535642), Some((match ((((C1[30] & 9223372036854775807) + (1u64 & 9223372036854775807)) / 8796093022208u64) % 0x4000000u64) { 0 => -25684i16, _ => (14230i16 % ((p16 & 16_383) + 1)) })), Some(S2::K2)) }), pick((((1627821187i32 & 1_073_741_823) + (<i32 as Make>::make(19374) & 1073741823i32)) == 747689031), Pair { a: (52i8 ^ ((if (C1[(G0 as usize) % 37] >= C1[(G0 as usize) % 37]) { 0x0i8 } else { 97i8 }) & (0b100111i8 % ((1i8 & 63) + 1)))), b: (-128i8 | ((76i8 >> 1) % -1i8)) }, Pair::new((127u16 as i8), 66i8))))))), (add_i8((((-(105i8 >> 1)) & 7) * (38i8 & 7i8)), -55i8) & 107i8)), (Pair::new(-3i64, 1i64), Pair::new(74i32, 68i32), -32i8))), E1::V0 { x0: S2::K2, x1: -93 }), 80i8), E1::V0 { x0: S2::K2, x1: <i8 as Make>::make(70937) });
    let r19: Pair<i32> = f0((Pair::new(44i16, S2::K2),), (Pair { a: (!(!-1_955_631_599_340_433_687i64)), b: 7821796393253956334i64 }, r18, 7i8), E1::V0 { x0: S2::K2, x1: -3 });
    for i20 in 0..C1.len() {
        let mut k21: u32 = 0;
            k21 += 1;
            let v23: f64 = (('b24: { if (42_345u16 != { let b25: u16 = (0x5fu16 >> (C1[14] & C1[i20 % 37])); b25 }) { break 'b24 18.822f64; } ('b26: { if (-1i16 <= S2::K2) { break 'b26 pick((8.564f64 != (0i8 as f64)), -114825.0f64, pick((21i8 > pick(true, -64i8, 44i8)), -71.331f64, 73.303f64)); } 32.666f64 }) }) * (match i20 { 1 | 2942590370 => 22.407f64, 22usize | 536870913 | 4165399471 => -86.819f64, 0xaffcbb36..2952575826 => -1.0f64, 0..64 if (C1 == C1) => 3.14159f64, _ => 43.463f64 }));
            let v29: i64 = pick(((pick::<u16>((!(128u8 != 0)), 61_526u16, <u16 as Make>::make(10271)) ^ pick((((match (C1[(k21 as usize) % 37]).cmp(&C1[(G0 as usize) % 37]) { Ordering::Less => 9774610626632757047u64, Ordering::Equal => C1[32], Ordering::Greater => 7881588476587238223u64 }) % 32_768u64) != 0), 45u16, 60u16)) >= 22020), (match i20 { 0 => (match ((50u16 ^ ((!r19.a) as u16)) % 127u16) { 0 => (33i64 & 4611686018427387903), _ => <i64 as Make>::make(65806) }), _ => (conv_err(((r19.a & 1073741823) - ((r19.a | r18.b) & 1073741823))) as i64) }), (&G0).val());
    }
    let r35: E1 = f2(pick::<((u8, i32, i32), Option<i16>, Pair<i8>)>((1939397681isize >= <isize as Make>::make(7393)), (((0b101000u8 << ((match (((C1[(G0 as usize) % 37] & 2147483647) * (C1[(G0 as usize) % 37] & 2147483647)) % 4611686018427387904u64) { 0 => u16::make(23643), _ => 48u16 }) & 7)), i32::make(50215), i32::from(20546u16)), Some(S2::K2), pick(((((S2::K2 & 16_383) + (0b1001001i16 & 16383)) <= S2::K2) & (!(89usize <= 61))), Pair { a: ((-57i8 & (-1i8 | pick(false, 33i8, -9i8))) | (((76i8 >> (i8::make(3232) & 7)) & 63) - ((41i8 & (!1i8)) & 63))), b: sub_i8((68i8 / (((G0 as i8) & 63) + 1)), (div_i8(-20i8, 0x21i8) / (((div_i8(-98i8, 8i8) ^ i8::make(46768)) & 63) + 1))) }, Pair::new(97i8, -1i8))), (((C1[(S2::K2 as usize) % 37] as u8), (r18.b % ((<i32 as Make>::make(94924) & 1073741823) + 1)), r19.get(less(&G0, &G0))), Some((S2::K2 % ((S2::K2 & 16_383) + 1))), Pair { a: i8::make(81540), b: (pick(r19.cmp(&r18).reverse().is_ge(), (conv_err(r18.b) as i8), ((-38i8 & 63) + (69i8 & 63))) ^ (((3i8 & 7) * (-96i8 & 7)) & (((0b11001i8 & 7) * (68i8 & 7)) % -100i8))) })));
    let r42: E1 = f2(pick((!((<i8 as Make>::make(77887) >> (0b1000011i64 & 7)) == 0)), ((pick::<u8>(((6.72e-9f32 + 339449.105f32) <= -276676.85), 9u8, 38u8), (r18.b & (r19.a % ((19i32 & 1073741823) + 1))), ('b36: { if (usize::make(47186) >= ('b37: { if (!false) { break 'b37 usize::from(2u8); } <usize as Make>::make(2272) })) { break 'b36 r19.a; } { let b38: i32 = r19.a; (b38 ^ r18.b) } })), Some(S2::K2), Pair::new(((pick((61usize >= 0usize), -6i8, 97i8) & 63) + (86i8 & 63)), pick::<i8>((((C1[(G0 as usize) % 37] & C1[(S2::K2 as usize) % 37]) % 9223372036854775808u64) == 0), 95i8, (match r35 { E1::V0 { x0: _, x1: p39 } => i8::make(41030) })))), ((15u8, ('b40: { if ((G0 % 25u32) == 0) { break 'b40 r18.a; } 1765403395i32 }), (r19.b / -7i32)), Some(i16::make(83312)), ('b41: { if (-32_767i16 < pick(((42u64 % 137438953472u64) != 0), S2::K2, -1i16)) { break 'b41 Pair::new((if (i32::from(pick(true, true, false)) <= r18.a) { 65i8 } else { i8::make(32448) }), 79i8); } Pair::new((77i8 << (pick(false, 1usize, 0b1100100usize) & 7)), ((-18i8 & 34i8) << ((95u8 >> ((S2::K2 as u32) & 7)) & 7))) }))));
    let mut v43: u64 = u64::make(82393);
    'l45: for i44 in 8usize..9 {
        let v46: char = (if (r42 != ('b47: { if less(&r19, &pick::<Pair<i32>>((((98i8 % 3i8) > 0) ^ i44.cmp(&i44).then(i44.cmp(&i44)).is_lt()), r18, r19)) { break 'b47 apply(f2, (match i44 { 1024usize..=1017390480 => (((('b49: { if (!(r18 <= r19)) { break 'b49 207u8; } 19u8 }) & 132u8), r19.a, ((pick((1i64 > i64::MIN), pick((' ' < '\u{10ffff}'), r19.b, -2147483648i32), i32::make(21495)) & 32767) * ((94i32 & ((pick::<i32>(false, -1212819055i32, 37i32) & 32767) * ((r19.a >> (r18.a & 31)) & 32767))) & 32767))), Some(S2::K2), Pair { a: -91i8, b: (if (r42 == apply(f2, ((252u8, <i32 as From<u8>>::from(0x26u8), ('b50: { if r18.cmp(&('b51: { if matches!(i44, 0b11111111111111111111111111111110 if (((61u32 & G0) % 2u32) != 0)) { break 'b51 r18; } (if true { Pair { a: i32::make(1085), b: div_i32((((r19.b % (((r19.b / 15i32) & 0x3fffffff) + 1)) & 32767) * (r19.a & 32767)), r19.a) } } else { Pair { a: r19.b, b: (210u8 as i32) } }) })).is_ne() { break 'b50 ((r18.a & 32767) * (r18.a & 32767i32)); } -1223958963i32 })), Some((((1i8 & 63) - (<i8 as From<bool>>::from(false) & 63)) as i16)), Pair::new(i8::make(41613), (match (11i8).cmp(&add_i8((0x60i8 & -13i8), 0b101i8)) { Ordering::Less => 0x42i8, Ordering::Equal => ((49i8 >> (-3i8 & 7)) ^ 5i8), Ordering::Greater => 16i8 }))))) { (((((51i8 & 63) + (0b100101i8 & 63)) % 4i8) & 63) + ((((5i8 / ((23i8 & 63) + 1)) & 63i8) - (6i8 & 63)) & 63)) } else { i8::make(84549) }) }), 0x15..25 if (r35.cmp(&E1::V0 { x0: S2::K2, x1: <i8 as From<bool>>::from(true) }) == Ordering::Equal) => (((169u8 % 16u8), r18.b, i32::make(93813)), pick((((0b100010u8 % 128u8) >> (((7i64 & 4_611_686_018_427_387_903) - (-5459656280333924126i64 & 4611686018427387903)) & 7)) >= 67), Some(((77i16 % ((S2::K2 & 16383) + 1)) | 29_412i16)), pick(S2::K2.cmp(&S2::K2).then(S2::K2.cmp(&26i16)).is_ge(), None, Some((S2::K2 << (r18.b & 15))))), Pair::new((-112i8 & (pick::<i8>((!false), -35i8, 85i8) & 0b111010i8)), 13i8)), 0usize..1 => (pick(false, (100u8, r19.a, (pick(((-9_223_372_036_854_775_807i64 / ((51i64 & 4611686018427387903) + 1)) != 23), 51851u16, (44u16 >> (8u8 & 15))) as i32)), (((pick(matches!(v43, _ if ((pick::<u32>(((87i64 % i64::MIN) < 0), 37u32, (match (i44 % 536870912usize) { 0 => pick::<u32>(PartialEq::ne(&r18, &r18), pick(true, G0, 0x3466dd1bu32), pick::<u32>(true, 3_669_259_707u32, 1561572710u32)), _ => G0 })) % 16u32) != 0)), ((119u8 | 128) - (154u8 & 0x7fu8)), 57u8) ^ ('\\' as u8)) ^ 0u8), r19.a, pick::<i32>(((G0 > G0) ^ (r19.cmp(&r18).is_eq() || (match r42 { _ => true, _ => false }))), ((match (G0).cmp(&G0) { Ordering::Less => G0, Ordering::Equal => 3359687079u32, Ordering::Greater => 9u32 }) as i32), pick(((-13i64 % 0x80000000000000i64) < ((-7193949163447363746i64 & 4611686018427387903) + (7515723759860920551 & 4611686018427387903))), r19.get(matches!(v43, 14_784_312_278_152_880_004..=18446744073709551614 if ((47i32 >= (((1004963333 >> (78i8 & 31)) << (-3706155344573235235i64 & 31)) << (i44 & 31))) | (u64::make(4813) < pick(((conv_err(r19.a) as i32) == (r18.a & 21)), v43, ((0b1111000001001000110100000111011100100100000011001110101111111101u64 | 9223372036854775808) - (18446744073709551615u64 & 0x7fffffffffffffff))))))), ((((58i32 & 1073741823) - (r18.a & 1_073_741_823)) & 1073741823i32) + ((r18.a | r19.b) & 1073741823)))))), Some(i16::make(37216)), Pair::new(-74i8, ((-6i8 / ((-17i8 & 63) + 1)) % (((-59i8 | 127i8) & 63) + 1)))), 3_973_701_946 => ((93u8, pick(((!(C1 < [(match (('b52: { if false { break 'b52 (conv_err(r19.a) as u8); } u8::make(23332) }) % 100u8) { 0 => C1[(S2::K2 as usize) % 37], _ => ('b53: { if matches!(S2::K2, 29_420..29_421) { break 'b53 (if (99i16 >= S2::K2) { v43 } else { pick(false, C1[1], v43) }); } ('b54: { if (!false) { break 'b54 11467389842892334733u64; } pick(false, v43, 0u64) }) }) }); 37])) | (S2::K2 > i16::make(32537))), r18.a, <i32 as Make>::make(7832)), r18.a), Some(S2::K2), Pair { a: -78i8, b: -118i8 }), _ => ((pick((isize::make(3651) != (<isize as Make>::make(53143) ^ isize::make(14595))), (((((108u8 & 127) + (2u8 & 127)) / 128u8) & 127) + (((v43 as u8) % 4u8) & 127)), ((4u8 & 7) * (111u8 & 7))), r18.b, pick::<i32>(((if (r18.a >= -1427781051) { 51i16 } else { S2::K2 }) <= S2::K2), (G0 as i32), (((r18.b / 255i32) & 1073741823) + (((r19.a & 32767) * ((false as i32) & 32767)) & 1_073_741_823)))), (match i44 { 0..88 if (((<i8 as Make>::make(62699) << (G0 & 7)) % 2i8) >= -59) => (if (r19 == r19) { pick::<Option<i16>>(true, Some(i16::from((if (!(true != true)) { -32i8 } else { 82i8 }))), None) } else { Some((S2::K2 / 256i16)) }), p55 @ 183792104usize..=2531253330usize => pick::<Option<i16>>(r42.partial_cmp(&r42).is_none(), Some({ let b57: i16 = S2::K2; (b57 ^ pick::<i16>((G0 <= G0), S2::K2, (((!S2::K2) & 16383) + (((S2::K2 & 16383i16) - (S2::K2 & 16_383)) & 16_383)))) }), Some(S2::K2)), 14 => None, 829164997 => Some(S2::K2), w56 => Some(S2::K2) }), Pair::new(0i8, 53i8)) })); } r42 })) { '\r' } else { '0' });
        let mut v58: u64 = pick((match v43 { 131064..131_071u64 => true, _ => false }), ((if (r19.a > pick::<i32>((r19.cmp(&r19).reverse().is_le() ^ (true || false)), r18.a, r18.b)) { C1[i44 % 37] } else { C1[(v43 as usize) % 37] }) & add_u64(pick::<u64>((i44 > i44), C1[35], 94u64), (C1[i44 % 37] >> (1u32 & 63)))), first(&C1[..], ((v43 & 2147483647) * (v43 & 2147483647))));
    }
}
