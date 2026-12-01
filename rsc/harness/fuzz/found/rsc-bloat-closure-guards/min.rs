#[derive(Clone, Copy, Debug, PartialEq)]
struct S0 {
    f0: Result<bool, i32>,
    f1: Result<i64, i32>,
    f2: char,
    f3: &'static str,
    f4: usize,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct S1 {
    f0: i64,
    f1: S0,
    f2: u8,
    f3: bool,
    f4: [i16; 1],
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum K1 {
    V0 = 56,
    V1,
    V2,
    V4,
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
fn call_once<R, F: FnOnce() -> R>(f: F) -> R {
    f()
}
fn by_ref<R, F: Fn() -> R>(f: &F) -> R {
    f()
}
fn on_ref<T, R, F: Fn(&T) -> R>(x: &T, f: F) -> R {
    f(x)
}
fn keep<A, R, F: Fn(A) -> R>(f: F) -> F {
    f
}
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C, a: A) -> C {
    g(f(a))
}
fn fold_with<T: Copy, F: Fn(T, T) -> T>(xs: &[T], init: T, f: F) -> T {
    let mut acc = init;
    acc
}
const C0: [i8; 27] = [-19i8; 27];
const C1: i32 = -134217729;
fn add_i32(a: i32, b: i32) -> i32 {
    if (b > 0 && a > i32::MAX - b) || (b < 0 && a < i32::MIN - b) { a } else { a + b }
}
fn add_i64(a: i64, b: i64) -> i64 {
    if (b > 0 && a > i64::MAX - b) || (b < 0 && a < i64::MIN - b) { a } else { a + b }
}
fn div_u64(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { a / b }
}
fn div_usize(a: usize, b: usize) -> usize {
    if b == 0 { a } else { a / b }
}
fn sub_i32(a: i32, b: i32) -> i32 {
    if (b < 0 && a > i32::MAX + b) || (b > 0 && a < i32::MIN + b) { a } else { a - b }
}
fn f6() -> i8 {
    fn l1(x0: i32, x1: u64, x2: i32) -> bool {
        ('b2: { if (-349789.723f32 > -0.0) { break 'b2 (!(C0 != (match x0 { p3 @ 3..=0b11111111 if (match x2 { 7..13 => true, _ => false }) => C0, -599109289 | -18 | 53 | 91 if (x2 != (if (C0 == keep(|c5: [i8; 27]| -> [i8; 27] { C0 })(C0)) { (call2(|c6: Option<i64>, c7: [f64; 3]| 17u16, (match x0 { -464_091_304i32 | -134_217_728 | 1 | 30 => None, _ => None }), [49.455f64; 3]) as i32) } else { 1073741823 })) => C0, p9 @ -11..=-5 => C0, w10 => C0 }))); } true })
    }
    let mut v11: char = '\\';
    if (64i16 == 0) {
        if ({ let b29: i32 = C1; C1 } != C1) {
            match C1 {
                _ => {
                        let mut v60: (S1,) = (match v11 { '0' | '\\' => (S1 { f0: add_i64(0x8fa73edc29fe524i64, 0x1fi64), f1: (if ((v11 >= v11) ^ ((C1 % -16777216i32) < 0)) { call_once(move || S0 { f0: Err((((C1 >> (70i64 & 31)) & 1073741823) - ({ let b62: i32 = 1i32; (b62 ^ ('b63: { if (153657624i32 >= C1) { break 'b63 (2u16 as i32); } call1(|c64: i32| c64, C1) })) } & 1073741823))), f1: Err(-1_153_332_628i32), f2: '\r', f3: "line\nbreak", f4: ({ let r65: usize = by_ref(&|| 793610688usize); r65 } >> (57i16 & 31)) }) } else { ('b66: { if (0x39i64 <= (82i64 / 10i64)) { break 'b66 S0 { f0: call0(|| -> Result<bool, i32> { Ok(true) }), f1: Ok((39i64 % i64::MIN)), f2: v11, f3: "x y z", f4: ((0b111111111111111111111usize << ((-16323i16 as u8) & 31)) / 4194304usize) }; } S0 { f0: Ok(true), f1: Err(sub_i32((Holder { f: |c67: i32| (compose(|c68| "a", |c69: &'static str| -> i32 { C1 }, 479676211i32) >> (((40usize & 32767) * (92usize & 0x7fff)) & 31)), n: 45u32 }).run(C1), compose(|c70: Option<f64>| (-6191679959325183054i64, (({ let b72: usize = (100usize / (60usize | 1)); (b72 ^ (2_577_533_777usize >> (40isize & 31))) } & 2147483647) + ((80usize ^ 0x29usize) & 0x7fffffff))), |c71| 1i32, (match v11 { '\u{e9}' if (false > false) => None, '_' | '\\' => None, _ => None })))), f2: on_ref(&v11, |c73| (if (100i8 < C0[(C1 as usize) % 27]) { on_ref(&(K1::V2), |c74| -> char { '\u{e9}' }) } else { (if (true >= false) { '"' } else { *c73 }) })), f3: "rsc", f4: div_usize(42usize, 46usize) } }) }), f2: ((((0x11u8 | 2u8) / (59u8 | 1)) / 64u8) / (67 | 1)), f3: false, f4: on_ref(&(twice(|c76| c76, 0xc892607ausize)), |c75| [72i16; 1]) },), 'Q' | '\'' => keep(|c77: (S1,)| -> (S1,) { (if ((C1 % -32768i32) > 0) { c77 } else { (match C1 { p85 @ 281216033i32..=1977190788i32 if l1({ let b86: i32 = C1; (b86 ^ C1) }, (61u64 ^ div_u64(11028445141498366290u64, 51u64)), p85) => (|c88: K1| -> (S1,) { (S1 { f0: (-4841184117706691699 | (match c88 { K1::V1 => 0x49i64, K1::V4 => 85i64, K1::V2 => (match C1 { -942320189 => 90i64, 491683842..491683874i32 if (C1 <= (C1 & 25)) => 8537367995733925077i64,
                                47..=0x399da70e => 1i64, p90 if (p90 == 2006297060) => 4_254_894_852_428_111_057i64, _ => 96i64 }), K1::V2 if (match C1 { 7..15 => true, _ => false }) => (-33_965_434_831_920_223i64 >> (14u16 & 63)), _ => (-7471825292936111875i64 | 9163718280220444689i64) })), f1: S0 { f0: Err((C1 & ((2113835732 - ((536870912u32 & (1_820_080_528u32 % (94u32 | 1))) & 255)) as i32))), f1: Err(((0b1000101100011001100010011010101i32 & 0x3fffffff) - (call0(|| C1) & 1073741823))), f2: (if matches!(c88, K1::V0) { '"' } else { (0x41u8 as char) }), f3: "x y z", f4: call1(|c91| call1(|c92| ((3338352520usize & 2147483647) + ((c91 % c91) & 2147483647)), (match c91 { p93 if ((matches!(C1, 45..75 if (-14.346f32 < (match c91 { 2 | 989130350 => 333311.004f32, w94 => -45.345f32 }))) ^ ('z' > '\u{1F600}')) && l1((if ((0x6eu8 >> (((((8202087302240313024u64 & 2147483647) * (0xa3dea7463b73f38cu64 & 2_147_483_647u64)) & 2147483647) * ((65024291630434074u64 | 15071931173549489362u64) & 2147483647)) & 7)) == 122) { C1 } else { ((((add_i32(C1, C1) & keep(|c95: u16| 99i32)(2047u16)) << (3417905941778314618i64 & 31)) & 1073741823) - (((C1 & 1073741823) + (C1 & 0b111111111111111111111111111111)) & 1073741823)) }), ((10028798616006662292 | ((6_424_513_427_929_873_823u64 | 2u64) / (11_184_256_481_963_700_569 | 1))) << (41u64 & 63)), -16)) => 37_383u16, p96 => 0u16 })), 45usize) }, f2: 14u8, f3: ((!l1(C1, 44, ((((((twice(|c97| C1, C1) & 1073741823) - ((C1 / ((-3i32 & 1073741823) + 1)) & 1073741823)) & C1) & 1073741823) - (compose(|c98: i32| -> Option<u32> { Some(29u32) }, |c99: Option<u32>| C1, C1) & 1073741823)) << ((82isize | (1_179_033_624isize / (((-(0b1001111isize >> 1)) & 1_073_741_823) + 1))) & 31)))) && l1(('b100: { if (((match C1 { -930_989_468..-930989465 => -1i64, _ => -7_456_634_090_515_118_787i64 }) >= (c88 as i64)) ^ (268435455u32 == 737144479)) { break 'b100 add_i32(-1i32, C1); } ({ let b102: i32 = C1; (b102 ^ C1) } / ((C1 & 0x3fffffff) + 1)) }), 11835022893161129189u64, -3)), f4: [1i16] },) })(K1::V1), 31 => ((match C1 { _ if (((c77.0.f2 % 64u8) != 0) & ((C1 / 0x10000i32) > C1)) => call1(|c104| S1 { f0: c77.0.f0,
                                f1: c77.0.f1, f2: c77.0.f2, f3: c77.0.f3, f4: c77.0.f4 }, C1), 31..=961587856 => S1 { f0: c77.0.f0, f1: c77.0.f1, f2: c77.0.f2, f3: c77.0.f3, f4: c77.0.f4 }, -1_622_782_314 | -1_241_655_941 | 0xd | 623_707_146 => c77.0, _ => S1 { f0: -1, f3: c77.0.f3, ..c77.0 } }),), w87 => c77 }) }) })((S1 { f0: (55 / ((-1 & 4611686018427387903) + 1)), f1: S0 { f0: call1(|c78: u64| -> Result<bool, i32> { Ok(true) }, 0x2f4d56ca37866e33u64), f1: Ok(((95i64 & 2147483647) * (-18i64 & 2147483647))), f2: '\u{3bb}', f3: on_ref(&([1u16, ((1u16 & 32767) + (((46498u16 & 32767) + (34_429u16 & 32767)) & 32767))]), |c79| "ABCdef"), f4: compose(|c80| -> char { (81u8 as char) }, |c81| 14usize, [(0i16 % -32768i16), -10142i16, -25827i16, -4i16, ((77i16 & 16_383) + ((83i16 | (!-5036i16)) & 16383)), -21590i16]) }, f2: (0xd7 ^ (match v11 { 'a'..='z' => 0x1du8, 'A'..='Z' => 26u8, '\0'..=' ' => 0xa5u8, '0'..='9' if (C1 == C1) => 184u8, w82 => 88u8 })), f3: twice(|c83| (!((C1 < C1) ^ (74u32 == 0x3ede3a8u32))), true), f4: call_once(move || [(('b84: { if ((78u8 == 49) ^ (0x45i64 == 0x15)) { break 'b84 -257i16; } ((15_826i16 % -11i16) / -9i16) }) | 16_069i16)]) },)), p61 => (S1 { f0: 2153178942409512432, f1: S0 { f0: Ok(false), f1: Ok(8i64), f2: v11, f3: "quote\"q", f4: 2usize }, f2: 215, f3: true, f4: [100i16; 1] },) });
                    }
                }
            }
    }
    let mut v144: i8 = (match (call0(|| (226u8 % ((((1053657 * (((2isize & 1073741823) - ((Holder { f: |c145: [i8; 4]| 40isize, n: 64u32 }).run([C0[9], ('b146: { if (-7i32 > compose(|c147: f64| -2475718621690591745i64, |c148| C1, (63.744f64 % -80.68f64))) { break 'b146 (((|c149: &'static str| -> i8 { C0[(C1 as usize) % 27] })("0123456789") & 63) + (C0[(C1 as usize) % 27] & 63)); } C0[(C1 as usize) % 27] }), ((((47i8 & 7) * (fold_with(&C0, C0[18], |c150: i8, c151: i8| c151) & 7)) & 63) + (C0[(C1 as usize) % 27] & 63)), (C0[1] >> ((C0[(C1 as usize) % 27] << (0x19u16 & 7)) & 7))]) & 1073741823)) & 255)) as usize) as u8) | 1))) % 100u8) { 0 => C0[(C1 as usize) % 27], _ => (C0[(C1 as usize) % 27] / ((-2i8 & 63) + 1)) });
    v144
}
fn main() {
}
