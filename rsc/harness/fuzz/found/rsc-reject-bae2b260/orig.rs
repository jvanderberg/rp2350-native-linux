// fuzz seed 711095 hazard 0.08
#[derive(Clone, Copy, Debug, PartialEq)]
struct S0 {
    f0: f64,
    f1: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct S1(S0, S0);

#[derive(Clone, Copy, Debug, PartialEq)]
struct S2(f32);

#[derive(Clone, Copy, Debug, PartialEq)]
struct S3 {
    f0: Pair<bool>,
    f1: [bool; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum E0 {
    V0(u32, i64, i8),
    V1(f32, i64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum E1 {
    V0(f32, i32),
    V1 { x0: i32, x1: u64 },
    V2(i32),
    V3,
    V4,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum K0 {
    V0,
    V1 = 118,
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
    fn get(&self, first: bool) -> T {
        if first { self.a } else { self.b }
    }
    fn flip(self) -> Pair<T> {
        Pair { a: self.b, b: self.a }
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

fn apply<T, U>(f: fn(T) -> U, x: T) -> U {
    f(x)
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

impl Val for char {
    fn val(&self) -> i64 {
        *self as i64
    }
}

impl<T: Val> Val for Pair<T> {
    fn val(&self) -> i64 {
        self.a.val() * 3 + self.b.val()
    }
}

impl<A: Val, B: Val> Val for (A, B) {
    fn val(&self) -> i64 {
        self.0.val() - self.1.val()
    }
}

impl<T: Val> Val for &T {
    fn val(&self) -> i64 {
        (**self).val() + 7
    }
}

fn total<T: Val>(xs: &[T]) -> i64 {
    let mut s = 0;
    for i in 0..xs.len() {
        s += xs[i].twice();
    }
    s
}

fn both<A: Val, B: Val>(a: &A, b: &B) -> i64 {
    a.val() + b.twice()
}

trait Make {
    fn make(n: u32) -> Self;
}

impl<T: Make + Copy> Make for Pair<T> {
    fn make(n: u32) -> Self {
        Pair { a: T::make(n), b: T::make(n + 1) }
    }
}

fn build<T: Make + Val>(n: u32) -> i64 {
    T::make(n).val() + T::make(n).twice()
}

impl Val for i8 {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
    }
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

impl Val for u16 {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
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

impl Val for S0 {
    fn val(&self) -> i64 {
        self.f1.val()
    }
}

impl Val for S1 {
    fn val(&self) -> i64 {
        self.0.val() + self.1.val()
    }
}

impl Val for S3 {
    fn val(&self) -> i64 {
        self.f0.val()
    }
}

const C0: [u16; 6] = [21u16, 0x5b9u16, 54954u16, 0u16, 48u16, 48u16];

fn add_i32(a: i32, b: i32) -> i32 {
    if (b > 0 && a > i32::MAX - b) || (b < 0 && a < i32::MIN - b) { a } else { a + b }
}

fn add_i64(a: i64, b: i64) -> i64 {
    if (b > 0 && a > i64::MAX - b) || (b < 0 && a < i64::MIN - b) { a } else { a + b }
}

fn add_i8(a: i8, b: i8) -> i8 {
    if (b > 0 && a > i8::MAX - b) || (b < 0 && a < i8::MIN - b) { a } else { a + b }
}

fn add_isize(a: isize, b: isize) -> isize {
    if (b > 0 && a > isize::MAX - b) || (b < 0 && a < isize::MIN - b) { a } else { a + b }
}

fn add_u16(a: u16, b: u16) -> u16 {
    if a > u16::MAX - b { a } else { a + b }
}

fn add_u32(a: u32, b: u32) -> u32 {
    if a > u32::MAX - b { a } else { a + b }
}

fn add_u64(a: u64, b: u64) -> u64 {
    if a > u64::MAX - b { a } else { a + b }
}

fn add_u8(a: u8, b: u8) -> u8 {
    if a > u8::MAX - b { a } else { a + b }
}

fn add_usize(a: usize, b: usize) -> usize {
    if a > usize::MAX - b { a } else { a + b }
}

fn div_i16(a: i16, b: i16) -> i16 {
    if b == 0 || (a == i16::MIN && b == -1) { a } else { a / b }
}

fn div_i32(a: i32, b: i32) -> i32 {
    if b == 0 || (a == i32::MIN && b == -1) { a } else { a / b }
}

fn div_i64(a: i64, b: i64) -> i64 {
    if b == 0 || (a == i64::MIN && b == -1) { a } else { a / b }
}

fn div_i8(a: i8, b: i8) -> i8 {
    if b == 0 || (a == i8::MIN && b == -1) { a } else { a / b }
}

fn div_isize(a: isize, b: isize) -> isize {
    if b == 0 || (a == isize::MIN && b == -1) { a } else { a / b }
}

fn div_u16(a: u16, b: u16) -> u16 {
    if b == 0 { a } else { a / b }
}

fn div_u32(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { a / b }
}

fn div_u64(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { a / b }
}

fn div_u8(a: u8, b: u8) -> u8 {
    if b == 0 { a } else { a / b }
}

fn div_usize(a: usize, b: usize) -> usize {
    if b == 0 { a } else { a / b }
}

fn mul_i16(a: i16, b: i16) -> i16 {
    let p = a as i32 * b as i32;
    if p > i16::MAX as i32 || p < i16::MIN as i32 { a } else { a * b }
}

fn mul_i32(a: i32, b: i32) -> i32 {
    let p = a as i64 * b as i64;
    if p > i32::MAX as i64 || p < i32::MIN as i64 { a } else { a * b }
}

fn mul_i64(a: i64, b: i64) -> i64 {
    if a > -2147483648 && a < 2147483648 && b > -2147483648 && b < 2147483648 { a * b } else { a ^ b }
}

fn mul_i8(a: i8, b: i8) -> i8 {
    let p = a as i32 * b as i32;
    if p > i8::MAX as i32 || p < i8::MIN as i32 { a } else { a * b }
}

fn mul_isize(a: isize, b: isize) -> isize {
    let p = a as i64 * b as i64;
    if p > isize::MAX as i64 || p < isize::MIN as i64 { a } else { a * b }
}

fn mul_u16(a: u16, b: u16) -> u16 {
    let p = a as u32 * b as u32;
    if p > u16::MAX as u32 || p < u16::MIN as u32 { a } else { a * b }
}

fn mul_u32(a: u32, b: u32) -> u32 {
    let p = a as u64 * b as u64;
    if p > u32::MAX as u64 || p < u32::MIN as u64 { a } else { a * b }
}

fn mul_u64(a: u64, b: u64) -> u64 {
    if a < 4294967296 && b < 4294967296 { a * b } else { a ^ b }
}

fn sub_i16(a: i16, b: i16) -> i16 {
    if (b < 0 && a > i16::MAX + b) || (b > 0 && a < i16::MIN + b) { a } else { a - b }
}

fn sub_i32(a: i32, b: i32) -> i32 {
    if (b < 0 && a > i32::MAX + b) || (b > 0 && a < i32::MIN + b) { a } else { a - b }
}

fn sub_i64(a: i64, b: i64) -> i64 {
    if (b < 0 && a > i64::MAX + b) || (b > 0 && a < i64::MIN + b) { a } else { a - b }
}

fn sub_i8(a: i8, b: i8) -> i8 {
    if (b < 0 && a > i8::MAX + b) || (b > 0 && a < i8::MIN + b) { a } else { a - b }
}

fn sub_isize(a: isize, b: isize) -> isize {
    if (b < 0 && a > isize::MAX + b) || (b > 0 && a < isize::MIN + b) { a } else { a - b }
}

fn sub_u16(a: u16, b: u16) -> u16 {
    if a < b { b - a } else { a - b }
}

fn sub_u32(a: u32, b: u32) -> u32 {
    if a < b { b - a } else { a - b }
}

fn sub_u64(a: u64, b: u64) -> u64 {
    if a < b { b - a } else { a - b }
}

fn sub_u8(a: u8, b: u8) -> u8 {
    if a < b { b - a } else { a - b }
}

fn sub_usize(a: usize, b: usize) -> usize {
    if a < b { b - a } else { a - b }
}

fn f0(a0: &mut S2, a1: u16, a2: &E1, a3: Option<(f32, u64, bool)>, a4: f64) -> Result<Pair<u16>, &'static str> {
    if (0i16 == 56) {
        let v1: char = '"';
        let &Pair { a: mut v3, b: mut v4 }: &Pair<u32> = &Pair { a: ((((u32::make(25964) & pick::<u32>(true, 11u32, 738780007u32)) / (2671846539u32 | 1)) | 2147483648) - (4294967294u32 & 2_147_483_647)), b: 1798463082u32 };
    }
    if (!(C0 != C0)) {
        let mut v5: f32 = ((pick::<f32>((127i16 >= i16::make(44713)), a0.0, (-(i32::make(32358) as f32))) / a0.0) * ((('b6: { if ((239u8 as f32) != (if (!false) { (*a0).0 } else { a0.0 })) { break 'b6 -99298.0f32; } a0.0 }) + (pick((-2147483648i32 != (match a3 { Some((p7, _, false)) => i32::MAX, None if (((0u64 < 0x6e5517ef1b79a3b0) == (0x8c875098usize < (((78usize ^ 75) & 2147483647) + (0x1d0f876e & 2147483647)))) != (((59i32 << (a1 & 31)) >> ((match a1 { 0..46295 => 33i64, w8 => -9_223_372_036_854_775_807i64 }) & 31)) <= (i32::make(9000) | 0b1011011))) => 47i32, None => 0b11010i32, p9 => 1_949_354_281i32 })), -12208.9f32, 94.697f32) as f32)) + 7.47e-15));
        let mut v10: i8 = (if (pick::<char>((((if (true == false) { 2147483648u32 } else { 0x46u32 }) != ((0x2 & 32767) * ((match a3 { _ => 1111861388u32 }) & 32767))) | (match a3 { None => true, _ => false })), '\r', '\t') < '\t') { sub_i8(i8::make(32375), -14i8) } else { (if (0x841a2c1au32 < ((((C0 != pick(true, C0, [C0[(a1 as usize) % 6], (((pick((0x79726eeeusize == 0xc3d92bd8usize), (C0[(a1 as usize) % 6] ^ 0x85adu16), C0[5]) >> (536870911i32 & 15)) & 32767) + (C0[1] & 32767)), a1, ((((a1 & 32_767u16) + (((match a1 { p11 @ 61..=95u16 if true => p11, w12 => a1 }) >> a1) & 0x7fffu16)) & 32767) + (a1 & 32_767)), ((((((a1 & 127) * (48u16 & 127u16)) & 32767) + (a1 & 32767)) << (('b13: { if (-1i16 == -6i16) { break 'b13 2isize; } (1937881397isize << (7i16 & 31)) }) & 15)) ^ ({ let b14: u16 = (a1 % (C0[(a1 as usize) % 6] | 1)); (b14 ^ a1) } & C0[(a1 as usize) % 6])), a1])) as u32) & 32767) * (('b15: { if (match a1 { 36_229 => true, _ => false }) { break 'b15 ((3566158702u32 & 2147483647) + (1073741824u32 & 2147483647)); } 23u32 }) & 32767))) { ('b16: { if (('b17: { if (pick(false, -921298297i32, -1124059301i32) >= pick(false, 405205908i32, 35i32)) { break 'b17 0b1100100u32; } 88u32 }) < ((if (!true) { 524_287u32 } else { 33554431u32 }) & ('b18: { if (!true) { break 'b18 2175650679u32; } u32::make(62139) }))) { break 'b16 (78i8 & i8::make(87229)); } 0i8 }) } else { 127i8 }) });
    } else {
        match a3 {
            None if matches!(a3, None) => {
                let mut v23: u8 = 15;
                for i24 in 15usize..=0x11 {
                    let t25: Option<u16> = Some(u16::make(14939));
                    println!("f0{:?}{v23:_>5}{:?}", t25, *a2);
                    if (false >= ((i32::make(86085) >> (v23 & 31)) >= sub_i32(8192i32, -1327537603i32))) {
                        return (match a1 { 29u16 => Err("0123456789"), 16384 | 20504 | 47010u16 => Ok(Pair { a: (-27370i16 as u16), b: C0[i24 % 6] }), 85 => Ok((if (2091621232508532008i64 <= 67i64) { ('b27: { if ((!true) == (match a1 { 61u16..0x48 => true, _ => false })) { break 'b27 ('b28: { if (match v23 { 0..=100 => true, _ => false }) { break 'b28 Pair::new(a1, ((C0[(v23 as usize) % 6] & 127) * (((a1 | 32_768) - (C0[(a1 as usize) % 6] & 32767)) & 127))); } Pair { a: (a4 as u16), b: ('b29: { if (218u8 >= (v23 / (pick(false, 234u8, v23) | 1))) { break 'b29 a1; } (a1 >> (1022769076062824327i64 & 15)) }) } }); } Pair::new((a1 * (a1 & 62u16)), { let b30: u16 = ((a1 ^ a1) ^ a1); (b30 ^ 87u16) }) }) } else { pick((true > true), Pair { a: ('b31: { if (48i64 < ((2_333_245_710_829_574_039i64 & -14) % (((C0[(v23 as usize) % 6] as i64) & 4611686018427387903) + 1))) { break 'b31 a1; } (a1 % (a1 | 1)) }), b: ({ let b32: u16 = (((63u16 >> (i32::MAX & 15)) | 32768u16) - (a1 & 32767)); (b32 ^ first(&C0[..], 0x11u16)) } & (((a1 & 32767) + (a1 & 32_767)) / a1)) }, pick((77i8 >= 70), Pair { a: (((mul_u16(C0[(a1 as usize) % 6], a1) & a1) | 32768) - ((a1 / (C0[(v23 as usize) % 6] | 1)) & 32767)), b: C0[(a1 as usize) % 6] }, Pair { a: first(&C0[..], C0[(v23 as usize) % 6]), b: (36776u16 ^ (a1 | (a1 - a1))) })) })), 31_936 if (C0 != C0) => Err("back\\slash"), w26 => Ok((if (((i24 | i24) >> (i24 & 31)) <= pick(('~' >= '\0'), i24, i24)) { (match i24 { 39..58 => Pair { a: w26, b: ((C0[(w26 as usize) % 6] & 127) * ((C0[(a1 as usize) % 6] >> (97u16 & 15)) & 127)) }, 0b1010111 => Pair { a: ((((11430u16 & 127) * (44893u16 & 127)) | 32768) - ((a1 >> (89u16 & 15)) & 32767)), b: C0[(a1 as usize) % 6] }, 27 if (-2044478056i32 < -395_116_644) => Pair { a: ((10u16 | 32768) - (pick((true < pick::<bool>(true, true, false)), 11891u16, a1) & 32767)), b: 92u16 }, p33 @ 2usize..=1908756661 => Pair { a: (if false { C0[i24 % 6] } else { ('b35: { if (-33.240f64 < a4) { break 'b35 ((w26 & 127) * (w26 & 127)); } w26 }) }), b: a1 }, _ => Pair { a: (((0x8u16 << a1) & 127) * (C0[i24 % 6] & 127)), b: 7u16 } }) } else { Pair::new(C0[(a1 as usize) % 6], a1) })) });
                    }
                    match C0 {
                        [p36, p37, .., p38] => {
                            println!("f0{}", ('b53: { if ((((8293384100935003863u64 << (40isize & 63)) & 2147483647) * ((match p36 { 24_202 => (if true { 68u64 } else { 2_251_799_813_685_249u64 }), _ => 0xdu64 }) & 2147483647)) > (match p36 { p55 @ 13..=0b111111111 => 62u64, w56 => 55u64 })) { break 'b53 76u64; } 62u64 }));
                            if let Some((p57, 88 | 10741046324293061587, p58)) = a3 {
                                println!("f0 | {:0<6}", p57);
                                let mut v59: [f32; 58] = [('b60: { if (0i32 <= 1) { break 'b60 (-0.0f32); } ('b61: { if p58 { break 'b61 ((-(*a0).0) / p57); } (*a0).0 }) }); 58];
                            } else {
                                let mut v62 = pick((-22842i16 >= mul_i16(-32768i16, (-3185i16 & (91i16 ^ (-11_337i16 / ((-32768i16 & 16383) + 1)))))), a4, a4);
                                print!("f0 {v62:#^10.4} {:x>8}\n", false);
                            }
                        }
                        [p39, p40, p41, .., p42, _, p43] => {
                            let None = a3 else { break; };
                        }
                        [p44, p45, .., p46, p47, p48] => {
                        }
                        [p49, p50, p51, _, p52, _] => {
                            match ((32i8 ^ 44i8) ^ -13i8 ^ -3i8 ^ i8::make(54810) ^ i8::make(8116) ^ pick((a3 != a3), i8::make(91530), i8::make(77673)) ^ 66i8 ^ i8::make(54981) ^ ((17i8 & 63) + ((match a1 { 0..37 => -101i8, p63 @ 69..=u16::MAX => (56i8 >> (89i16 & 7)), 8 => i8::make(44442), 0 | 0b11011 | 43u16 => -114i8, _ => (43i8 % ((-16i8 & 63) + 1)) }) & 63)) ^ ((i8::make(64751) & 63) - (((i8::make(23847) & 0xdi8) % (((if false { 26i8 } else { ((126i8 & 63) - (5i8 & 63)) }) & 63) + 1)) & 63)) ^ pick((((134217729i32 as f32) <= a0.0) || (first(&C0[..], 38531u16) <= C0[(a1 as usize)])), 52i8, 26i8)) {
                                -3 => {
                                    if let Some((_, 16072892691268441649, true)) = a3 {
                                        let mut v65: u64 = 642409433079181665;
                                        let v66: [i16; 395] = [((((-16i16 << (pick(true, 245454092i32, 0x31090a13i32) & 15)) | 28415i16) & 0x7f) * ((if (!(a3 == Some(((((-17899i16 & 127) * (256i16 & 127)) as f32), ((pick((v65 >= v65), (-5702731710850932076i64 >> (i24 & 63)), total(&C0[..])) as u64) & 56u64), ((false != pick((true < false), pick::<bool>(true, false, true), true)) | (pick((false & false), 875_580_137isize, 84isize) <= -13)))))) { (match a3 { p67 => -32767i16 }) } else { (((511i16 ^ 82i16) & 0b1111111) * (i16::MAX & 127i16)) }) & 127)); 395];
                                        let v68: i32 = ((((215u8 & 127) + ((((v23 ^ (u8::make(52792) >> ((v66[(v65 as usize) % 395] | v66[(v23 as usize) % 395]) & 7))) | 128) - (v23 & 0b1111111u8)) & 127)) & (u8::make(61815) >> (0b11u64 & 7))) as i32);
                                    } else {
                                        a0.0 = (((if (a4 < a4) { (pick::<f32>((0u32 < 99), (a0.0 % -184426.423f32), (match a1 { 0xd7aa => 14.664f32, _ => a0.0 })) / pick((false && false), 2.0f32, pick(false, a0.0, -773955.816573f32))) } else { a0.0 }) + a0.0 + a0.0 + (-17i32 as f32) + (v23 as f32) + 0.3 + a0.0) / ((pick((a3 == a3), -461875.8f32, (pick::<f32>((94i32 == 61), (*a0).0, ((*a0).0 * (*a0).0)) * ((-8489926841946909438i64 as f32) + -667226.95353f32))) % a0.0) + (match p52 { p70 @ 17..=55469u16 if true => (a0.0 % ((*a0).0 * a0.0)), 0..=19573 => (*a0).0, w71 => -31.789f32 })));
                                    }
                                    let mut v72: u64 = (0xfu64 ^ ((-({ let b73: i16 = 32766i16; (b73 ^ 0x5f32i16) } >> 1)) as u64) ^ 37 ^ pick((59u32 != u32::make(78913)), 1851836503405329338u64, ((u64::make(98374) & 2147483647u64) * (u64::make(45939) & 2147483647))) ^ 13904894481802689815 ^ ((('b74: { if (1.4e11f32 > a0.0) { break 'b74 (sub_u64(10210285866156445877u64, (match a3 { Some((p75, 7932591119942050675..7932591119942050706, true)) => 6093757708308093874u64, _ => 4469830247635828958u64 })) % (5313992547801706615u64 | 1)); } (if (C0 == C0) { (61u64 & 10618176925409959324u64) } else { pick((false >= false), pick(true, 13_326_369_866_414_989_681u64, 24u64), 33u64) }) }) & 9223372036854775807) + ((match p51 { 1 => 0x800000u64, 19..=0x3d81 if ((a3 == a3) | (matches!(a3, Some(_) if (v23 == (3 << ((first(&C0[..], p50) | p50) & 7)))) & (7_509_386_170_148_036_421u64 != 18_446_744_073_709_551_615))) => 0b1110100001001011100101101001001000011100101110110101101111111u64, 0..0x20 => 52u64, 0x5eabu16 => 68u64, _ => 1u64 }) & 9223372036854775807)) ^ 0xbb764875353b7a8c ^ u64::make(11387) ^ ((((77 & 0x7fffffffffffffff) + ((((pick(false, 12_309_622_537_823_691_355u64, 51u64) & 2147483647) * (12341919095913248055u64 & 2_147_483_647u64)) | ((((0x5a | 9223372036854775808) - (9524428200835167128u64 & 9223372036854775807)) & 2147483647) * ((19 ^ 37) & 0b1111111111111111111111111111111))) & 9223372036854775807)) & 0x7fffffff) * (((pick(('\u{3bb}' >= '\u{3bb}'), (44u64 >> (19i8 & 63)), 10264046702931331465u64) / (pick::<u64>((match a3 { None => true, _ => false }), 0xaae54efba2b80588u64, (69u64 << (46u64 & 63))) | 1)) >> (((i32::make(37653) & 32767) * (-1100559881i32 & 0b111111111111111)) & 63)) & 2147483647)) ^ pick((!(a3 != a3)), (((6u32 as u64) & 2147483647) * (((9612885664142415842u64 | 16488426365438799027u64) ^ 14196696162283516839u64) & 2147483647)), { let b77: u64 = (mul_u64((16827491451235483855u64 % (62u64 | 1)), ((11977496546333049552u64 & 2147483647) * (0b11101011010010000100100111000111011110001011010101000010110010u64 & 2147483647u64))) & (pick(false, 85u64, 30u64) % (35184372088832u64 | 1))); (b77 ^ 8_388_608u64) }));
                                }
                                -2 => {
                                    println!("f0{:+}{:E}", p52, p49);
                                }
                                -1 => {}
                                0 => {
                                    if ((((match p52 { p78 @ 23652..=28_656 if (i32::make(41387) < 325783474) => C0.len(), 0..31_611 => i24, p79 @ 74u16..=8303 => i24, _ if ((((!(!pick(true, 0x200000i32, 2147483646i32))) & 1073741823) - ((((match p51 { p80 @ 10867..=65535 if ((a3 == a3) == (u32::make(43784) == 3931373503)) => 7078919417896678571u64, 92..=59175 => 1495160552861886977u64, 0 | 53 | 54u16 | 0x5e08 => 28u64, w81 => 4_294_967_295u64 }) < 14405457403224957166u64) as i32) & 1073741823)) <= -10) => i24, 0..0xbbee => i24, w82 => i24 }) | 4_076_221_822usize) + i24) <= { let b83: usize = usize::make(4661); (b83 ^ (((if (!((false != true) | (true == false))) { pick::<usize>(((-77i8 >> (79i64 & 7)) == i8::make(42801)), (100120532usize & i24), usize::make(69599)) } else { (if (426_926_729u32 < 95) { i24 } else { i24 }) }) | 2147483648) - (((if (9.92e-24f32 > 491539.3637f32) { (4.57e82f64 + 603171.2683f64) } else { a4 }) as usize) & 2147483647))) }) {
                                        if (((a1 - pick((p52 == first(&C0[..], p51)), ('b84: { if (!false) { break 'b84 p52; } p52 }), p52)) & ((p52 | 32_768) - ((v23 as u16) & 32767))) < p52) {
                                            return Err("a");
                                        }
                                        match a3 {
                                            Some((p85, p86, true)) => {
                                                let mut v23: u32 = ((match a3 { Some((p90, 25 | 75u64 | 92 | 885_890_139_898_035_729, true)) => 0x52u32, _ => 148489737u32 }) | pick::<u32>((('b92: { if (pick((false ^ true), 2_147_483_646isize, -537_428_353isize) > -1) { break 'b92 ('b93: { if (((-1236061050522005185i64 & 2147483647i64) * (622_331_980_259_847_104i64 & 2147483647)) >= (-(-4736165834266635910i64 >> 1))) { break 'b93 57i16; } 0x7681i16 }); } ((-8i16 & 127) * (({ let b94: i16 = 0b1000000001i16; (b94 ^ 15230i16) } / ((mul_i16(36i16, 30326i16) & 16383) + 1)) & 0x7f)) }) >= (12424 | pick::<i16>((u32::MAX == (128u32 % (45 | 1))), ((68i16 % ((6988i16 & 16383i16) + 1)) & (39i16 / ((92i16 & 16383) + 1))), 62i16))), 3370739284u32, ((((0b1001111011001000100101010111000u32 | 2147483648) - (3480799422u32 & 2147483647)) | 2_147_483_648) - (7u32 & 2147483647u32))));
                                            }
                                            Some((p87, 0xffffffffffff9u64..4_503_599_627_370_497, true)) => {
                                                println!("f0, {:9}, {}, {:.2}, {:?}", p51, p87, a4, a3);
                                            }
                                            w88 => {
                                                let mut v95: i32 = 68;
                                                let mut v96: usize = (((0x7 & (C0.len() + i24)) | div_usize((add_usize(i24, ((2448320144usize & 32767) * (C0.len() & 32_767))) / ((4_294_967_294usize | sub_usize((2097151usize | 17usize), i24)) | 1)), (((95u32 & { let b97: u32 = 3605037553u32; (b97 ^ u32::MAX) }) << (-35i8 & 31)) as usize))) | i24);
                                            }
                                        }
                                        if ((((pick::<f32>((4095isize != 1545741379), (if true { a0.0 } else { 5.49e-24f32 }), (-81.418f32 + (*a0).0)) / (a0.0 + (9.65e15f32 + 1.63e-23f32))) * pick((a3 == a3), pick((C0 == C0), pick(false, a0.0, a0.0), a0.0), (a0.0 + (v23 as f32)))) + a0.0 + ((a0.0 % (*a0).0) / -44.422f32) + (*a0).0 + ((if true { (((*a0).0 + (*a0).0) * -68.270f32) } else { ((-a0.0) + a0.0) }) + a0.0) + a0.0 + (((v23 as f32) % a0.0) - pick::<f32>((-1_819_499_004i32 > -11i32), a0.0, (-906644.26f32 % (-a0.0)))) + (((((*a0).0 - (*a0).0) * a0.0) * (pick::<f32>(true, (*a0).0, a0.0) + (--29.251f32))) - ('b98: { if true { break 'b98 pick::<f32>((C0 != C0), a0.0, ((*a0).0 + a0.0)); } (*a0).0 })) + ((3057813848usize << (first(&C0[..], p51) & 31)) as f32) + (-(-(pick(true, a0.0, 4.49e-6f32) % (*a0).0))) + (*a0).0 + (((*a0).0 + pick((4i32 >= -1739339514i32), 0.5f32, (*a0).0)) * pick::<f32>((false == (true != false)), pick::<f32>((v23 <= 1), (a0.0 + (*a0).0), -177457.0f32), -49633.673f32))) < ((-85.753f32 / (if ((v23 as char) >= '\r') { (match p52 { 34 | 57975u16 if (!(33.557f32 <= (*a0).0)) => (if false { a0.0 } else { -97.128f32 }), 51164 => (a0.0 + (*a0).0), 66u16 => pick(true, a0.0, (*a0).0), 93u16 | 0x58e1u16 | 33_492 | 51960 if ({ let b99: u32 = pick::<u32>((C0 == C0), u32::make(33291), 839420743u32); (b99 ^ ((if ('\'' <= '"') { pick(true, 4294967295u32, 2781633707u32) } else { (a0.0 as u32) }) << (pick::<u8>((C0 != C0), (80u8 / (v23 | 1)), v23) & 31))) } < 4078684087) => pick(false, a0.0, a0.0), w100 => pick(true, -169193.0f32, (*a0).0) }) } else { (*a0).0 })) % ((a4 + (48.963f64 - pick((true & true), a4, a4))) as f32))) {
                                            match v23 {
                                                2u8 => {
                                                    if (a3 == pick(false, a3, a3)) {
                                                        continue;
                                                    }
                                                }
                                                3u8 => {
                                                    match ((i64::make(24901) as u8) / ((if (C0 == pick((268435456u32 > 1), (if (false ^ true) { C0 } else { C0 }), C0)) { ('b101: { if true { break 'b101 (if (90i64 == -10) { (u8::make(37697) & pick::<u8>(false, 0x4eu8, v23)) } else { u8::make(29717) }); } (match p52 { 71 | 96 => v23, _ => v23 }) }) } else { ((*a0).0 as u8) }) | 1)) {
                                                        5..41u8 => {
                                                            let mut v104: [f64; 541] = [((if (131_072i32 <= 0) { 855210.2f64 } else { a4 }) + (a4 - (a4 + a4))); 541];
                                                        }
                                                        _ if (true && (match p50 { 98u16 => true, _ => false })) => {
                                                            print!("f0 {:?}\n", *a2);
                                                        }
                                                        39 | 69u8 | 220 if (((((-625881.599276f32 * a0.0) as u64) != 0x858cea13fcd84a0d) && (match a3 { Some((_, 7 | 15 | 140_737_488_355_327 | 11721167771018447924, _)) => true, _ => false })) && ((0x0u32 >= ((85u32 < 3_279_433_333) as u32)) & ((pick(true, false, false) == (-19isize > 37isize)) ^ false))) => {
                                                            if (((2605819626u32 & 32767) * (739323594u32 & 32767u32)) != ('b105: { if ((((49i16 <= 0x52) && (a4 > a4)) && (0x7a24cdb88e3c4319u64 == ((0x5a & 2147483647) * (73u64 & 2_147_483_647)))) & (C0 != C0)) { break 'b105 4_294_967_295u32; } 268435457u32 })) {
                                                                return Ok(Pair::new(((i24 as u16) / (((C0[i24 % 6] | C0[(v23 as usize) % 6]) / (add_u16(first(&C0[..], a1), ((p49 | 32_768u16) - (a1 & 32767))) | 1)) | 1)), C0[(p49 as usize) % 6]));
                                                            }
                                                            let v106: i32 = ((({ let b107: i32 = -1264562275i32; (b107 ^ 0x7ffffffei32) } & ((((pick(((C0 != C0) != (131072u32 >= 2_781_885_439)), 516542400i32, 0x33i32) & 32767) * ((if (matches!(i24, 2773994867) && (false & true)) { 77i32 } else { i32::make(20567) }) & 32767)) & 0x3fffffff) - (((match p52 { p108 if (((('b109: { if (10u64 != 14_416_562_975_652_950_846) { break 'b109 33i16; } -6675i16 }) / ((43i16 & 16_383) + 1)) >= -13851i16) || (24i32 >= { let b110: i32 = (((0b110110u64 as i32) & 32767) * (1_073_741_825i32 & 0b111111111111111)); (b110 ^ (0x3di32 ^ 5i32)) })) => -63273059i32, 23u16..=86 => -882234658i32, 68 if (1u16 >= 51) => 0x5di32, p111 @ 2328u16..=40934 => pick(false, 135_965_886i32, 0x3ci32), 0x1d | 83 | 11376 | 63432 => 3i32, w112 => -77262604i32 }) ^ 0i32) & 1073741823))) & 1073741823) - ((match a1 { p113 @ 12u16..=0xa7e7u16 => ((-92_885_548i32 & 32767) * (-15i32 & 32767)), 37u16 | 50 => ((i32::make(75865) & 1073741823) - (('b115: { if true { break 'b115 ((0b1001000101111001100010001011100i32 & 1073741823) + ((true as i32) & 1073741823)); } (match v23 { 0..169 => 452069270i32, _ => 1_188_310_807i32 }) }) & 1073741823i32)), p114 => (('b117: { if ((C0 != [p114, ((p50 & 127) * (p50 & 0x7f)), ('b118: { if ((4_359_256_498_714_415_474u64 & ((3580339019115111387u64 & 2147483647) * (38u64 & 2_147_483_647u64))) != 1073741824) { break 'b118 ((((p114 | 32768) - (u16::make(9781) & 32_767)) & 127u16) * (p52 & 0b1111111)); } p49 }), (62962u16 & (((55.23f32 % a0.0) as u32) as u16)), pick::<u16>((match i24 { 0xc8d39420usize => true, _ => false }), p52, p51), (p51 >> (16384i16 & 15))]) | (a3 == Some(((if (91i16 > 4) { a0.0 } else { (*a0).0 }), pick((1_614_568_832i32 > ((pick(true, 0x44i32, -1003701406i32) & 1073741823) - (2147483646i32 & 1073741823))), ((v23 << (total(&C0[..]) & 7)) as u64), ((u64::make(69920) & 9223372036854775807) + (34u64 & 9223372036854775807u64))), (match p51 { 0b1001010 => true, _ => false }))))) { break 'b117 ('b119: { if matches!(p52, _) { break 'b119 pick::<i32>(true, -14i32, 81i32); } i32::make(92413) }); } 51i32 }) % ((331394978i32 & 1073741823) + 1)) }) & 1073741823));
                                                        }
                                                        0b0u8..31 => {
                                                            let mut v120: [i64; 289] = (if matches!(v23, 0x0) { [6742768707115717871i64; 289] } else { [-7i64; 289] });
                                                            let mut v121: [usize; 344] = [((if (45usize != i24) { i24 } else { ((31usize & 32767) * (i24 & 32767)) }) & { let b122: usize = 52usize; (b122 ^ (((4108142670usize | 2147483648) - (0x12usize & 2147483647)) >> ((0i8 << (-2147483648isize & 7)) & 31))) }); 344];
                                                        }
                                                        _ => {
                                                            let v123: E0 = (if (match p50 { _ => true, _ => false }) { (if ((3939859545usize > (usize::make(49746) | 59)) && matches!(i24, 0..0b1110)) { E0::V1(((2281717609usize as f32) / a0.0), 34) } else { ('b124: { if (((-1026708318isize & 32767) * (0x10isize & 0x7fff)) <= pick(((C0 != C0) != (true != true)), (1463520329isize ^ 0isize), 128isize)) { break 'b124 E0::V0((7500138318273410212u64 as u32), 54, (1 % ((-128 & 63) + 1))); } E0::V0(u32::make(2659), (((i24 << (p49 & 31)) ^ div_usize({ let b125: usize = i24; (b125 ^ i24) }, i24)) as i64), 55) }) }) } else { E0::V0(1_854_682_514, (((-3_652_811_501_721_923_035 ^ 9223372036854775806) & 2147483647) * ((0b1u64 as i64) & 2147483647)), (83 ^ (29i8 | 127))) });
                                                            match p49 {
                                                                0b1111111111..=41926 => {
                                                                    let mut v128: (K0, u16) = (K0::V0, p52);
                                                                }
                                                                13..=9955 if (((-2147483647isize & 1073741823) - (pick((match p51 { 0x9bed | 0xe16cu16 | 65_535u16 => true, _ => false }), div_isize(62isize, 1585976634isize), ((18isize | 1_286_269_533isize) << (Val::val(&v23) & 31))) & 1073741823)) <= ((-571_977_404 & 0x3fffffff) + ((!131_073) & 1073741823))) => {
                                                                    let v129: u32 = (p52 as u32);
                                                                }
                                                                p126 if (a3 != a3) => {
                                                                    let v23: i16 = (('b131: { if (first(&C0[..], p49) == (C0[(p51 as usize) % 6] - a1)) { break 'b131 ((!pick::<i16>(((!true) ^ (-955069699i32 != 0)), -21143i16, 36i16)) << (('b132: { if (C0 != C0) { break 'b132 (pick::<isize>(matches!(a1, _), -983401746isize, (i24 as isize)) % ((0x5bisize & 1_073_741_823) + 1)); } (((-1isize & 1_073_741_823) - (-313051495isize & 1073741823)) ^ ('b133: { if ('\u{ff}' != '\\') { break 'b133 (-(1_048_576isize >> 1)); } (!-257573828isize) })) }) & 15)); } ((1552i16 & 16383) + (0x14i16 & 16383)) }) >> ((-(((0b1000111i64 & 4611686018427387903) - ((17i64 & 52i64) & 4611686018427387903)) >> 1)) & 15));
                                                                }
                                                                61 if ((-3i8 as u64) <= pick(((match p52 { 61197..61_200 => true, _ => false }) || (!(44i16 > 25_448))), 9_223_372_036_854_775_808u64, 1u64)) => {
                                                                    if let E0::V1(p134, _) = v123 {
                                                                        if false {
                                                                            let v135: Option<K0> = Some(K0::V0);
                                                                            v23 &= ((v23 | 128) - ((if ((0b11usize < i24) ^ ('\'' < pick::<char>((-9_223_372_036_854_775_807i64 < 4555172296422350397), (if true { '\u{1F600}' } else { '\'' }), '\r'))) { v23 } else { v23 }) & 127));
                                                                            println!("f0 | {i24:012} | {:02} | {:?}", p52, C0);
                                                                        } else {
                                                                            if (2_531_265_553u32 < (if ((23u64 << (total(&C0[..]) & 63)) >= (((0x4f34152bi32 & 1073741823) - ((1_007_920_684i32 << (-19i16 & 31)) & 1073741823)) as u64)) { (pick((pick((a4 < a4), 0x54i8, 126i8) != pick((a3 != a3), (-14i8 << (59i64 & 7)), (false as i8))), 418278950u32, div_u32(((0xe95f40aeu32 & 4096u32) & 3755173426u32), 0x2cu32)) ^ ((4294967294u32 & 2147483647) + (0x45572507u32 & 2_147_483_647))) } else { u32::make(91061) })) {
                                                                                if let E0::V1(p136, -8032576722026142471 | -11 | 0xa4295129601f5ef | 3318250456493361531) = v123 {
                                                                                    let mut v137: i64 = (match v23 { 99..143u8 if (!(((!(false != true)) == (!(p134 != 7.86e-3f32))) ^ true)) => add_i64(-2136577774356806283i64, add_i64(70i64, (-4999558368205645952i64 >> (0i8 & 63)))), 16..=0xe5 => ((-8589027551979515505i64 & 2147483647) * (-4396599569035258346i64 & 2147483647)), _ => ((83i64 & ('b139: { if ((p49 >= p50) ^ (16385i32 <= -1_806_873_260)) { break 'b139 (!(-(2147483647i64 >> 1))); } ((i32::MAX as i64) / (((55i64 ^ 0x40f9386a46b16de4i64) & 4611686018427387903) + 1)) })) >> (63u8 & 63)) });
                                                                                }
                                                                                let mut v140: i32 = ((-2103761504 & 1073741823) - (41 & 1073741823));
                                                                            } else if (1u32 > u32::make(53769)) {
                                                                                if (60u64 > (52 / ((((match p51 { 11056..=43055 => u64::make(6416), 63 => 0x4bu64, _ => 15146199996481388824u64 }) & 2147483647u64) * (13434138315398645350 & 0x7fffffff)) | 1))) {
                                                                                    return Err("0123456789");
                                                                                }
                                                                            } else {
                                                                                match p51 {
                                                                                    97u16 => {
                                                                                        let v143: S2 = pick((v123 != v123), *a0, *a0);
                                                                                    }
                                                                                    36 => {}
                                                                                    0xb457..46189u16 => {}
                                                                                    2 | 0xa6e7 => {}
                                                                                    0x5e => {}
                                                                                    _ => {}
                                                                                }
                                                                            }
                                                                        }
                                                                    } else {
                                                                    }
                                                                }
                                                                53 => {}
                                                                _ => {}
                                                            }
                                                        }
                                                    }
                                                }
                                                4 => {}
                                                _ => {}
                                            }
                                        } else {
                                        }
                                    } else {
                                    }
                                }
                                1 => {}
                                2 => {}
                                3 => {}
                                4i8 => {}
                                5 => {}
                                6 => {}
                                _ => {}
                            }
                        }
                        _ => {
                        }
                    }
                }
            }
            Some((_, p19, p20)) => {}
            Some((_, 0b110010, false)) => {}
            None if (C0 != pick::<[u16; 6]>(('\'' <= '9'), pick::<[u16; 6]>((a3 != a3), C0, C0), [(C0[(a1 as usize) % 6] / (a1 | 1)), sub_u16(a1, C0[(a1 as usize) % 6]), a1, ((C0[(a1 as usize) % 6] & 32767) + (a1 & 32767)), C0[3], first(&C0[..], (0u16 % (u16::make(10433) | 1)))])) => {}
            Some((p21, _, true)) => {}
            _ => {}
        }
    }
    pick::<Result<Pair<u16>, &'static str>>((((0x31i8 as f64) == (a4 * (-6.117 + pick(false, a4, a4)))) != ((!((0x57u32 << (12592031973241294558u64 & 31)) != { let b144: u32 = 16u32; (b144 ^ 18u32) })) == (((a0.0 * a0.0) % a0.0) >= (a0.0 + (*a0).0)))), (if (C0 == [a1; 6]) { Ok(Pair { a: C0[(a1 as usize) % 6], b: 4096u16 }) } else { ('b145: { if ((pick((3isize >= 1041773042isize), total(&C0[..]), 1i64) != 60i64) ^ (55u8 <= 24u8)) { break 'b145 Err("line\nbreak"); } Err("back\\slash") }) }), pick((!(((pick((32768i32 <= -97_264_094), 3158588533707797844u64, (13_719_623_174_691_353_092u64 & 18446744073709551614u64)) | 9223372036854775808) - (2147483647u64 & 9223372036854775807)) <= pick((matches!(a3, None if (((('b146: { if (250662198isize != -2147483647) { break 'b146 59i64; } a1.val() }) ^ 0i64) <= 65) || ((-104i8 ^ -62i8) > div_i8(((sub_i8(50i8, -81i8) & 7) * (0i8 & 7)), -94i8)))) || (true && false)), 0b1101000111111101101100011000001110100101110011010111101111010111u64, 81u64))), (if ((85u32 <= (match a3 { Some(_) => 0b10110000001011011010111001011001u32, Some(p147) => 3336631213u32, Some((p148, p149, p150)) => 58u32, w151 => 27u32 })) == (((68i64 & 2147483647) * (18i64 & 2147483647i64)) >= i64::MIN)) { Err("caf\u{e9}") } else { Ok(pick::<Pair<u16>>(((!sub_i8(31i8, 78i8)) >= ((1 / ((112 & 63) + 1)) % (((-69 % ((-95i8 & 63) + 1)) & 63) + 1))), (match a1 { 0..0b100000 => Pair { a: ((a1 | 32768) - ((((6737u16 | 32_768) - (((C0[5] & 32_767) + (a1 & 0x7fffu16)) & 32767)) / ((C0[(a1 as usize) % 6] - a1) | 1)) & 32767)), b: (-24_249i16 as u16) }, 15871..=51598u16 => Pair { a: u16::make(77281), b: ((match a1 { 56_782..=0b1111100000110000 => 49u16, _ => u16::make(54932) }) / (65534u16 | 1)) }, 0xc4a6 => Pair::new(((('b154: { if (pick(false, -28757i16, 88i16) != 7955i16) { break 'b154 pick((false != false), pick(true, 0b100110u16, C0[(a1 as usize) % 6]), C0[(a1 as usize) % 6]); } ((a1 & 127) * ((false as u16) & 127)) }) | 32768) - (a1 & 32767)), sub_u16((C0[1] << (0x371262e0isize & 15)), (((a1 ^ C0[(a1 as usize) % 6]) & 32767) + (33043u16 & 32767)))), 36..=7796 => Pair { a: ((C0[3] & 32767) + (((a1 & 127) * (a1 & 127)) & 32767)), b: a1 }, _ => pick(false, Pair::new(C0[(a1 as usize) % 6], first(&C0[..], (36u8 as u16))), Pair::new(sub_u16(18481u16, 10_353u16), first(&C0[..], pick((!(C0 != [((u16::make(13033) & 127) * (('\u{7f}' as u16) & 0b1111111)), (a1 & { let b155: u16 = first(&C0[..], (C0[(a1 as usize) % 6] ^ a1)); (b155 ^ C0[(a1 as usize) % 6]) }), C0[(a1 as usize) % 6], 0x2fu16, ((a1 * ('b156: { if (false | false) { break 'b156 C0[(a1 as usize) % 6]; } a1 })) / (first(&C0[..], 64u16) | 1)), ((C0[(a1 as usize) % 6] & a1) ^ C0[(a1 as usize) % 6])])), pick((!true), a1, (43i8 as u16)), C0[(a1 as usize) % 6])))) }), Pair { a: ((('b157: { if (!true) { break 'b157 (match a3 { _ if false => C0[4], Some((_, 54..=63, _)) => C0[(a1 as usize) % 6], p158 => a1 }); } 84u16 }) % (C0[(a1 as usize) % 6] | 1)) >> a1), b: ('b159: { if false { break 'b159 (C0[(a1 as usize) % 6] / a1); } a1 }) })) }), Ok(Pair { a: pick((a3 != a3), C0[(a1 as usize) % 6], ((((C0[(a1 as usize) % 6] & 72u16) | C0[4]) | 32768) - (((C0[(a1 as usize) % 6] & 127u16) * (a1 & 127)) & 32767))), b: { let b160: u16 = (('b161: { if (!false) { break 'b161 C0[0]; } C0[(a1 as usize) % 6] }) ^ C0[(a1 as usize) % 6]); (b160 ^ a1) } })))
}

fn f1() -> (Option<u16>,) {
    let v1: char = '\u{1F600}';
    let mut k2: u32 = 0;
    let v3: i16 = loop {
        k2 += 1;
        if k2 > 1 {
            break 95i16;
        }
        let v4: [f32; 204] = (match v1 { '9' if (v1 >= v1) => [(match v1 { 'z' => (-86.811f32), '\u{10ffff}' => ((C0[(k2 as usize) % 6] & C0[2]) as f32), '0'..='9' => 52.920f32, _ => (-32.221f32 + 74.541f32) }); 204], '\u{3bb}' => [-59740.7f32; 204], 'a'..='z' => pick((u8::make(17461) > pick::<u8>((1110745151i32 < ((-1 & 0x3fffffff) - (-2147483647 & 1073741823i32))), 14u8, 94u8)), [pick(((if (!false) { ((0x1i16 & 127i16) * (-1i16 & 127)) } else { -10_821i16 }) >= 8), 16777217.0f32, 737776.4606f32); 204], pick::<[f32; 204]>((match k2 { _ => true, _ => false }), [(-488922.7881f32 * (('b7: { if (638675542i32 >= 82i32) { break 'b7 (8.12e-12f32 - -962729.51f32); } 37.902f32 }) * 972569.46f32)); 204], pick((match k2 { 0..97u32 => true, _ => false }), pick::<[f32; 204]>((121884.9f64 <= -30.574), [(100.0f32 + pick((218367793i32 > 2018450515), (match v1 { p8 => 3.49e1f32 }), (-96.64f32 - -1.0f32))); 204], [pick((0x34u64 >= 6537280566331044867), ((pick::<f32>(false, 3.29e12f32, 95.561f32) % pick::<f32>(true, 49.207f32, 4.51e10f32)) * ((2.0f32 / -43.949f32) * 67.700f32)), (pick((-9_223_372_036_854_775_807i64 == -4_284_283_853_572_928_675), (match v1 { 'a'..='z' => 4294967296.0f32, '0'..='9' => -93.96f32, '0' | '~' => -10.489f32, _ => 6.36e22f32 }), 1e-7f32) * 3.14159f32)); 204]), pick((0b1010110u8 > 139), [('b10: { if (((29i64 & 4611686018427387903) - (-5073389782864807142i64 & 4611686018427387903)) > ((0x7348949b81beabe9 & 4_611_686_018_427_387_903) - (-4_958_471_029_946_649_633 & 4611686018427387903))) { break 'b10 pick::<f32>((9223372036854775806i64 <= -2964095745414160655), 1.30e6f32, (pick(false, 865478.0f32, 2.74f32) as f32)); } -15.956f32 }); 204], [(if (((-6i64 & 4611686018427387903) - (69i64 & 4611686018427387903)) > -7) { 465015.0f32 } else { 4.710f32 }); 204])))), '\u{3bb}' => [((match v1 { '\0'..=' ' => 490125.0f32, '0'..='9' => pick(true, -22.84f32, 5.73e2f32), 'a'..='z' => (69i8 as f32), _ => (-521575.04502f32 + 119609.8f32) }) - (C0[(k2 as usize) % 6] as f32)); 204], _ => [(if (!(C0 == C0)) { -90.344f32 } else { pick::<f32>(((44i16 <= -26933) && (k2 < k2)), (--9.622f32), pick(false, 1e10f32, 70.655f32)) }); 204] });
    };
    for i12 in -11i64..=-8 {
        if (match k2 { 3..=67 => true, _ => false }) {
            let mut v13: bool = (8.76e-5f32 < (17_735_973_413_088_078_907u64 as f32));
            for i14 in 4u32..5 {
                let mut o15: Option<u32> = Some(3);
                while let Some(n16) = o15 {
                    o15 = if n16 == 0 { None } else { Some(n16 - 1) };
                    let v17: &'static str = pick((!(u16::make(i14) >= (('b18: { if ((C0 == C0) || (!true)) { break 'b18 -13_008i16; } i16::make(i14) }) as u16))), pick::<&'static str>((!((pick::<usize>((match n16 { 1298961805..1298961849u32 => true, _ => false }), ((2820773501usize & 2147483647) + (1229320552usize & 2_147_483_647)), pick(v13, 8usize, 40usize)) as u64) >= 12717317062854210600)), "line\nbreak", "quote\"q"), pick::<&'static str>(((((match i12 { -5_453_309_660_260_136_353 | -17 | 562949953421313 | 18_014_398_509_481_985 => true, _ => false }) | (!v13)) == (('b19: { if (C0[2] > 2) { break 'b19 (-(v3 >> 1)); } v3 }) >= v3)) != (913364165780772839u64 == 0x59bb3500de47eb6f)), "rsc", "hello"));
                }
                for i20 in -69i8..-63 {
                    println!("f1{:?}{:#b}{:<11}", C0, (!((match i12 { p21 @ -19..=25 => p21, _ => (match k2 { p23 @ 61u32..=1263975109 => i12, p24 @ 2_241_223_150..=3638541812u32 => i12, _ => i12 }) }) << ((3i32 << (first(&C0[..], pick((C0 == C0), C0[(i12 as usize) % 6], C0[(v3 as usize) % 6])) & 31)) & 63))), v3);
                    match v3 {
                        -1 => {}
                        0 => {
                            let v27: f64 = (if v13 { (match v1 { '\u{1F600}' if (i12 != i12) => (i12 as f64), '\u{e9}' => pick::<f64>((-17isize >= pick((!v13), 93isize, ((27isize & 1073741823) - (0x12isize & 1073741823)))), pick((!('~' != v1)), pick(v13, pick::<f64>(v13, 9.62e-111f64, 6.36e154f64), -21.687f64), pick::<f64>((!true), 78.914f64, (542945.768f64 * 874248.8f64))), pick(matches!(v3, _), (pick(v13, -72.605f64, 89.251f64) - -19.502f64), -47777.12f64)), '0'..='9' => 2.25e-116f64, w28 => (match i20 { p29 @ 85..=94 => -8.721f64, p30 if (-17i32 == i32::make(i14)) => (if (v13 != v13) { (83.133f64 + 57.68f64) } else { -899578.63523f64 }), _ if (((match i12 { 2_116_130_737_708_580_107 if ((82u64 & (10711255470176803996u64 | ({ let b31: u64 = 9511261758647709187u64; (b31 ^ 5964095752285226346u64) } | (9514880747937746290u64 % (9256695196598296053u64 | 1))))) <= { let b32: u64 = 0u64; (b32 ^ 13_172_914_259_811_956_067u64) }) => C0[(i14 as usize) % 6], 137438953432..137438953472 => C0[(k2 as usize) % 6], p33 => ((C0[(k2 as usize) % 6] | 32768) - (C0[(i12 as usize) % 6] & 32767)) }) << ((4008695027u32 << ((153u8 ^ ((0x2u8 & 7) * (43u8 & 7))) & 31)) & 15)) > (C0[(i14 as usize) % 6] ^ 0x25)) => (-931654.0f64 * -59.504f64), -33..4 => (236182.9f64 * (-778905.5f64 * -44.881f64)), _ => 99.559f64 }) }) } else { (-((({ let b35: u8 = 48u8; (b35 ^ u8::make(i14)) } as f64) * 9.11e-183f64) / (((8.93e-151f64 % -80.531f64) / (if (v13 == v13) { -863281.607864f64 } else { -88.430f64 })) % (-2.5e3f64 / 198889.2f64)))) });
                        }
                        1 => {}
                        2 => {
                            let v36: i8 = (-128 % ((i20 & 63) + 1));
                            let v37: u32 = (if (matches!(i20, 63i8) != (('b38: { if (v13 & (C0 == C0)) { break 'b38 44_344u16; } (match i20 { 69 => C0[5], -128 | 2i8 | 62 => u16::make(i14), -10 => 32u16, 34..=44i8 if (!(0x270b626da6150fb2u64 <= 51u64)) => C0[5], _ => ((C0[(v3 as usize) % 6] | 32_768) - (C0[2] & 32767)) }) }) >= C0[(i14 as usize) % 6])) { { let b40: u32 = i14; (b40 ^ div_u32(k2, 2_265_776_394u32)) } } else { (pick((C0 != C0), (((((i14 | 2147483648) - (k2 & 2147483647)) & (1073741823u32 / (i14 | 1))) | 2147483648) - (i14 & 2_147_483_647)), div_u32({ let b41: u32 = k2; (b41 ^ i14) }, k2)) ^ i14) });
                        }
                        0b11 => {
                            match &C0[..] {
                                [] => {
                                    let mut v42: char = ((79u8 | (match k2 { 131072u32 => 17u8, p43 @ 0..=53 => 235u8, 1_186_708_214 => 20u8, 0 => 0x41u8, 67..=1_774_764_310 => 0x40u8, _ => (63u8 & u8::make(i14)) })) as char);
                                }
                                _ => {
                                    let mut v45: Result<i64, i32> = pick::<Result<i64, i32>>((match k2 { 84..=89 => true, _ => false }), Ok(both(&i14, &i14)), Err(i32::make(i14)));
                                }
                            }
                        }
                        _ => {}
                    }
                    if (match k2 { _ => true, _ => false }) {
                        let t52: Option<Option<isize>> = (if (((match v13 { true => (-(i20 >> 1)), false if (-1.0f64 > 354867.8) => i20, _ => i20 }) == i20) == v13) { Some(pick::<Option<isize>>((C0 == [((C0[(k2 as usize) % 6] & 32_767u16) + (((64u16 & ((C0[(k2 as usize) % 6] & 32767) + (C0[1] & 32_767))) << (((123u8 | 128) - (32u8 & 127)) & 15)) & 0x7fff)), 0x8cu16, (C0[1] / (((first(&C0[..], C0[(k2 as usize) % 6]) | 32768) - (78u16 & 32767)) | 1)), (('b47: { if (20.438f64 >= (-87.683 * 356210.27)) { break 'b47 (((C0[3] / (C0[1] | 1)) & 32767) + (C0[4] & 32_767)); } u16::make(i14) }) | C0[(i20 as usize) % 6]), C0[(i14 as usize) % 6], (C0[(v3 as usize) % 6] & (match v3 { p48 @ 1i16..=67 => C0[(k2 as usize) % 6], -8200 | 8 | 28 | 100 => C0[(i14 as usize) % 6], p49 @ -26989..=0x3e => 43u16, _ => (C0[4] << (-1564154855630908743i64 & 15)) }))]), Some(('b51: { if (32_767isize != 1853587808) { break 'b51 0x4e31ddceisize; } -1isize })), Some(4isize))) } else { Some(Some(add_isize(4isize, 2147483646isize))) });
                        print!("f1 {C0:?} {:?} {:#X}\n", t52, v3);
                    } else {
                        let mut v53: i64 = (v1.val() ^ (((v3 as i64) & 2_147_483_647) * (build::<i32>((i14 % 1000)) & 2147483647)) ^ ((i12 & 2147483647i64) * (i12 & 2_147_483_647)) ^ (({ let b54: i64 = i12; (b54 ^ i12) } ^ { let b55: i64 = ((Val::val(&v1) & 4611686018427387903) + (i12 & 4611686018427387903)); (b55 ^ i12) }) << (((-1_468_192_712isize & 1073741823) - (('b56: { if ((if v13 { 62u8 } else { 1u8 }) > (1 >> (v3 & 7))) { break 'b56 -1755784892isize; } pick::<isize>((0x190d1877u32 <= i14), isize::make(i14), pick(v13, 74isize, 78isize)) }) & 1073741823)) & 63)) ^ (!i64::make(i14)) ^ mul_i64(i12, i14.val()) ^ 27 ^ (match i12 { 9_166_557_768_315_714..9166557768315718 => v1.twice(), 17_592_186_044_417i64 => i12, -19..=8_043_328_517_333_091_496 => i12, w57 => w57 }) ^ (-(((i12 & 4611686018427387903) - (i12 & 0x3fffffffffffffff)) >> 1)));
                    }
                }
                let v58: i8 = (-87 % (((pick(false, (if (!(!true)) { ((i8::make(i14) & 63) - (i8::make(i14) & 63i8)) } else { 120i8 }), 55i8) ^ 69) & 63) + 1));
            }
        } else {
            match -1i8 {
                p59 if (((usize::make(52133) | 2147483648) - (C0.len() & 0b1111111111111111111111111111111usize)) == 20) => {
                    if (!(((59u32 & 2_147_483_647) + (('b65: { if (match k2 { 82099740 | 1560326627u32 | 2323670907 | 2987659000u32 => true, _ => false }) { break 'b65 k2; } k2 }) & 2147483647)) >= (if ((C0 == [({ let b66: u16 = ((C0[3] | 32768) - (mul_u16(37_386u16, C0[5]) & 32767)); (b66 ^ C0[(p59 as usize) % 6]) } & ((((6973765520567770783u64 as isize) as u16) & 127) * (C0[(p59 as usize) % 6] & 127))); 6]) | (((C0[(p59 as usize) % 6] % (C0[(i12 as usize) % 6] | 1)) >> (sub_i16(v3, v3) & 15)) < C0[(k2 as usize) % 6])) { ((pick((i12 > i12), k2, (k2 ^ k2)) << (i12 & 31)) & (((((k2 & 32_767) * (k2 & 32767)) << (pick(true, p59, p59) & 31)) & 2147483647) + (u32::make(35647) & 2147483647))) } else { pick::<u32>((C0 == C0), (if (!(v3 <= 4097i16)) { k2 } else { k2 }), ((3u32 | 2147483648) - (k2 & 2147483647))) }))) {
                        let v67: [i8; 654] = [(!p59); 654];
                        if ((if ((434_506_698u32 > k2) ^ (v67 != v67)) { ((k2 ^ k2) & k2) } else { k2 }) > 1) {
                            match k2 {
                                2_216_949_839 => {
                                    let v68: Option<i64> = None;
                                }
                                _ => {}
                            }
                            if (2i32 == (i32::make(61520) ^ i32::make(45537) ^ (127857.8274f32 as i32) ^ 0x8000001i32 ^ -1320029006 ^ ((((599_414_199 >> (p59 & 31)) % ((-988803175 & 1073741823) + 1)) & 1073741823) - (i32::make(8129) & 1073741823)) ^ i32::make(99038) ^ (match p59 { -128..62i8 => 18i32, p69 @ 27..=36 if ((if (match i12 { 46 => true, _ => false }) { (match v3 { 0b1000i16 if (k2 != ((37 | 2147483648) - ((k2 | { let b70: u32 = k2; (b70 ^ k2) }) & 2147483647))) => v3, -3960 | 7 => v3, 10i16 | 13 | 32 if ((1_501_468_490usize >> (u64::make(58628) & 31)) == (('b71: { if (((31i32 & 1073741823) + (67i32 & 1073741823)) != 0x29) { break 'b71 (&p69).val(); } p59.val() }) as usize)) => (-(-1689i16 >> 1)), _ => i16::make(18914) }) } else { v3 }) != 28) => { let b73: i32 = (-4i32 >> (0b100000i32 & 31)); (b73 ^ -1410586986i32) }, _ => i32::make(21633) }) ^ 256)) {
                                let mut v74: ([i32; 1],) = (('b75: { if (match i12 { -4_956_822_044_171_741_661..=0b1010111 => true, _ => false }) { break 'b75 [-2057395715i32; 1]; } pick::<[i32; 1]>(((false & false) && (false & true)), pick((v67[(k2 as usize) % 654] < p59), [(if (pick::<bool>((false >= false), (true && false), false) < true) { -178_705_548i32 } else { (!pick((!false), (match i12 { 0b10000100100011010111110111000111101110011110011111111111000011i64 => 2147483646i32, p76 @ -8_504_755_077_412_588_738..=1168880605627663484i64 => 51i32, p77 @ 1i64..=92i64 if ((((match p77 { i64::MAX => 48i32, 2669651508414154275 => 1548249821i32, w78 => 86i32 }) | 536870913i32) <= (0 / ((1144326131 & 1073741823) + 1))) && true) => -2147483648i32, w79 => 0b11010i32 }), (match p59 { 66i8 => -1710520891i32, 75i8 => -1860908219i32, w80 => 97i32 }))) })], [-6i32]), [-4i32; 1]) }),);
                                let mut v81: usize = (((((C0.len() & 32_767) * (pick((0x14u64 <= ((17597128598009594127 | 9223372036854775808) - (69 & 9223372036854775807))), (if (C0 != C0) { 64usize } else { pick(false, 2usize, 0b1010110101011101001010001000010usize) }), (((16usize | 2_147_483_648) - (87usize & 2147483647)) & 3502505781usize)) & 32767)) & 2147483647) + (65535 & 2147483647)) ^ (0xfffffffe & 0x0) ^ ('b82: { if ((({ let b83: u8 = 81u8; (b83 ^ 195u8) } | 67u8) as usize) > pick((u8::make(11293) >= 49u8), 13usize, 934456023usize)) { break 'b82 pick(((C0 == pick::<[u16; 6]>(false, C0, C0)) && ((-95.306f32 % 88.413f32) >= 701767.94887f32)), add_usize(99usize, 256_348_057usize), 77usize); } 0b1usize }) ^ pick((v67 == v67), ((!(!i12)) as usize), 3076112338usize) ^ usize::make(43388) ^ (((((((((80 % (68usize | 1)) | 2147483648) - (2_006_911_621usize & 2_147_483_647)) | 2147483648) - ((match v74 { _ => 300691536usize }) & 2147483647)) & 2147483647) + (pick(((5i64 == 31) != (k2 >= k2)), (if (C0[(v3 as usize) % 6] >= C0[(p59 as usize) % 6]) { 0b1usize } else { 1usize }), 2507668651usize) & 2147483647)) | 2_147_483_648usize) - ((((18734250 >> (v74.0[(k2 as usize) % 1] & 31)) & ((1_047_046_291 & 2147483647) + (C0.len() & 2147483647))) ^ ((match v3 { p84 if (!((12667u16 <= 4095u16) != (u64::make(82324) < ((10206655044241750300 % (17734826855893919423 | 1)) & (6520717658444659668 / (89 | 1)))))) => 6usize, -15..1 if false => 52usize, 38 => 1295290855usize, p85 @ 3..=32767i16 => 84usize, _ => 0b0usize }) | sub_usize(3_603_650_529usize, usize::MAX))) & 2147483647)));
                            } else if (i12 > (836202.7495f64 as i64)) {
                                let v88: (u64,) = (0x4fu64,);
                                if let _ = v88 {
                                    if let (92 | 1_512_060_634_733_565_641 | 8004743787340135369u64 | 18446744073709551614,) = v88 {
                                        if ((pick((((42.642f64 as f64) / ({ let b89: i16 = v3; (b89 ^ v3) } as f64)) < -396077.1148), { let b90: u16 = pick((-65.474f64 <= (438445.9242 * 84.966)), div_u16(0x400u16, C0[(k2 as usize) % 6]), u16::make(63156)); (b90 ^ C0[(v3 as usize) % 6]) }, ((pick((C0 == [C0[(k2 as usize) % 6], pick((((false & true) && (C0 != C0)) == ((true | false) != matches!(p59, 10i8))), 0xb86du16, 47728u16), ((((C0[(p59 as usize) % 6] >> (((v88.0 | 9223372036854775808) - (v88.0 & 9223372036854775807u64)) & 15)) | 32768) - ((C0[(v3 as usize) % 6] >> ((if true { -187518076isize } else { -719015782isize }) & 15)) & 32767)) << (29_846i16 & 15)), (if ((i64::make(32096) >> ((0b0u64 << (16i32 & 63)) & 63)) > ({ let b91: i64 = -17i64; (b91 ^ i12) } & (-(3 >> 1)))) { (pick((true < false), C0[1], 0xf578u16) | (C0[(v3 as usize) % 6] & C0[(v3 as usize) % 6])) } else { ((match v88 { (_,) => C0[4] }) % (('b92: { if (3936387961usize >= 47) { break 'b92 ((65534u16 & 32767) + (52u16 & 32767)); } pick::<u16>(true, C0[(p59 as usize) % 6], C0[0]) }) | 1)) }), 68u16, ('b93: { if ((3702u16 | (C0[(k2 as usize) % 6] & C0[(k2 as usize) % 6])) >= C0[(k2 as usize) % 6]) { break 'b93 (match v88 { (_,) => u16::make(21230) }); } (622372.7f32 as u16) })]), ((C0[5] & 127) * (C0[0] & 127)), ((C0[(v3 as usize) % 6] & 32767u16) + (33632u16 & 32767))) ^ pick((false & true), 0b10001u16, 86u16)) ^ C0[(v3 as usize) % 6])) <= (44 / (((match v88 { (_,) => 54usize }) as u16) | 1))) == ((match v3 { 3 => ((((i12 | -572890370369295670i64) & 4611686018427387903) - (pick(true, i12, 197633380528239240i64) & 4611686018427387903)) | i12), 3384i16 => (!build::<u32>(472)), -26213i16 => i12, -2 => i12, w94 => i12 }) != (!(i12 ^ -4317100546190834317i64)))) {
                                            let v3: Pair<K0> = Pair { a: (match k2 { p96 => K0::V1 }), b: K0::V0 };
                                            if ((((-30.416f32 != (match v88 { p97 => -777955.3f32 })) && ((((-54.577f32 + 1.0f32) * -36.335f32) * 285345.9457f32) <= -31.832)) || ((p59 <= v67[219]) & (v88 == v88))) != (-4isize != pick((i12 >= 4_898_092_116_868_020_799), (!(((match i12 { 7783415045667241050..7783415045667241087 => 1isize, 0x46i64 | 0x47 => 88isize, p98 @ 68..=2702953733830388029 => 0x46isize, _ => 78isize }) & 32767) * ((61isize << (pick(false, 2394479343usize, 4294967295usize) & 31)) & 32767isize))), isize::make(76432)))) {
                                                print!("f1, {:#?}, {:+.0}\n", v88, pick((((C0[(k2 as usize) % 6] | 32768) - (C0[(i12 as usize) % 6] & 32767)) < 26), (((100.291f32 % -151690.274192f32) - 648592.97294f32) + 335630.0f32), (75.625f32 / -1.236f32)));
                                                print!("f1 {:?} {v3:?}\n", v3);
                                                let mut v100: i8 = add_i8((('b101: { if (matches!(p59, i8::MIN..-127) & (C0 != pick::<[u16; 6]>(true, C0, C0))) { break 'b101 p59; } (v67[299] % ((((v67[643] & 63) + (v67[46] & 63i8)) & 63) + 1)) }) >> (85u32 & 7)), (0x3usize as i8));
                                            }
                                        } else if ((31322u16 < C0[(i12 as usize) % 6]) == (pick((1.0f64 > 89.285), pick(((-(v3 >> 1)) != { let b102: i16 = v3; (b102 ^ v3) }), pick::<f32>(matches!(p59, 17..0x27 if ((('b103: { if (!(p59 != p59)) { break 'b103 92isize; } (!10isize) }) != mul_isize(2147483646isize, mul_isize((52isize | -15isize), -1_548_552_691isize))) <= matches!(p59, -128..85))), (if true { 941386.0f32 } else { 100.140f32 }), -78.92f32), 1.5e-3f32), 8.6e13f32) != (('b104: { if (false <= false) { break 'b104 (match v1 { '\t' if (((-(i16::make(93407) >> 1)) < v3) != (v88 == ((match k2 { 62..=0x13bbe4e2 => u64::make(68803), 35_409_249 => ((v88.0 & 9223372036854775807) + (v88.0 & 9223372036854775807)), p105 @ 1..=32 => v88.0, 0..1344213528 => sub_u64(v88.0, (-14604i16 as u64)), _ => { let b107: u64 = v88.0; (b107 ^ v88.0) } }),))) => -2.5e3f32, '\u{80}'..='\u{10ffff}' => 56.475f32, w108 => 89.950f32 }); } 64.319f32 }) * (99.702f32 / -2.5e3)))) {
                                            let v109: i8 = { let b110: i8 = v67[(v3 as usize) % 654]; (b110 ^ ((pick((((C0[0] & 127) * (C0[2] & 127u16)) == C0[(k2 as usize) % 6]), 99i32, (-(128i32 >> 1))) > pick::<i32>(((i12 & 8464478484940454978i64) != i12), -7i32, (-1i32 ^ ('b111: { if (C0 != [(match k2 { p112 @ 64u32..=512 => first(&C0[..], C0[0]), p113 @ 10..=421_915_031 => (v1 as u16), 0b1110111101001111110001111000..=1280627921 => C0[(v3 as usize) % 6], 2933797325 => C0[(v3 as usize) % 6], 0b1010000101000000010101110110011u32 if (v67 != v67) => pick((!true), C0[2], (C0[4] | 29u16)), _ => C0[(p59 as usize) % 6] }), ((1.5e-3f32 + ((-82.553f32 + 729804.95f32) % (match v3 { 15 | 15_967 | 32766i16 => 27.936f32, p115 @ 1..=2 => 479451.5f32, 19..0x45 => 36.389f32, w116 => -33.331f32 }))) as u16), C0[(i12 as usize) % 6], (56.160f64 as u16), (C0[1] / (C0[1] | 1)), C0[1]]) { break 'b111 -619816750i32; } 16777215i32 })))) as i8)) };
                                            let mut v117: u64 = ((((((-108576.00303f64 + ('b118: { if (77isize < 1isize) { break 'b118 (-689531.0f64 * 33.862f64); } 56.532f64 })) as u64) | 9223372036854775808) - (v88.0 & 9223372036854775807)) & (match k2 { 1812646475 if ((((((3_055_805_542u32 & 2147483647u32) + (pick(true, 0b0u32, k2) & 2147483647)) >> ((&v109).val() & 31)) | 2147483648u32) - (k2 & 2147483647)) < (pick(((v1 as i16) != v3), pick((true && false), sub_u32(2_584_172_581u32, k2), ((43u32 & 32767) * (k2 & 32767))), ((k2 & 32767) * (u32::make(15658) & 32_767))) & k2)) => u64::make(95495), 114_709_386 => v88.0, 134_217_728 if (((C0 != (match v88 { (12_179_033_051_033_259_834,) => [first(&C0[..], C0[0]), ((C0[(v3 as usize) % 6] & 32767) + ((if ((3842019456usize % (257usize | 1)) == (false as usize)) { C0[(i12 as usize) % 6] } else { (C0[(v3 as usize) % 6] % (C0[(k2 as usize) % 6] | 1)) }) & 32767)), ('b120: { if matches!(v109, _) { break 'b120 div_u16(C0[(i12 as usize) % 6], C0[(k2 as usize) % 6]); } first(&C0[..], 58200u16) }), ((('b121: { if ((v67 != v67) | (v88.0 == v88.0)) { break 'b121 (if (i12 == i12) { (C0[(v109 as usize) % 6] ^ C0[(v3 as usize) % 6]) } else { C0[0] }); } ((60u16 & 32_767) + (79u16 & 32767)) }) & 32767) + (C0[(k2 as usize) % 6] & 32767)), (if ((C0[(i12 as usize) % 6] & 65_534u16) == C0[(k2 as usize) % 6]) { (C0[(v3 as usize) % 6] % (C0[4] | 1)) } else { 42_619u16 }), ('b122: { if ((4_294_967_294u32 >= pick(false, 4194305u32, k2)) == ((0x32i16 < -24133) == true)) { break 'b122 40u16; } u16::make(18833) })], (39 | 53 | 13_451_732_044_694_070_733,) if true => C0, p119 => C0 })) || (((match v88 { (_,) if (((pick::<f64>((C0[(v3 as usize) % 6] > 15), (5.74e-82f64 % 5.830f64), pick(false, 96.231f64, 100.0f64)) != 519558.73) & (matches!(p59, -128) & (!(true != false)))) == (((if (-477564422i32 != -456904443) { -541516.879f64 } else { -79.548f64 }) as u16) != C0[1])) => -568886.0f64, (0..0xe6a94f124c4575c7,) => 56.557f64, w123 => -11.960f64 }) * -26.43f64) != -69.957)) | matches!(p59, 44..0b110000)) => pick(false, (v88.0 & v88.0), v88.0), p124 @ 94..=4_294_967_294 => ((v88.0 >> (16i64 & 63)) >> (((first(&v67[..], v67[(i12 as usize) % 654]) & 63) - (v109 & 63)) & 63)), _ => (v88.0 << (v88.0 & 63)) })) >> (k2 & 63));
                                        } else {
                                            println!("f1 {:+} {:#?}", pick((-25864i16 > v3), (!v3), pick(false, (-20i16 << (div_i64(i12, ((-1_282_325_106_699_156_542i64 & 4611686018427387903) + (build::<i32>(478) & 4_611_686_018_427_387_903))) & 15)), v3)), C0);
                                        }
                                        if ((1481476794i32 > ((pick((match i12 { 17179869184i64 => true, _ => false }), 0x232d44e8i32, mul_i32(2147483646i32, (if true { 1_728_930_771i32 } else { -2147483648i32 }))) & 1_073_741_823) - ((if ((k2 > k2) || (match k2 { 78..97 => true, _ => false })) { 34i32 } else { i32::make(96381) }) & 1073741823))) || (((match v1 { 'A'..='Z' => (-0.5f32), 'a'..='z' => -70.237f32, '0' => -56.279f32, '\u{ff}' => pick::<f32>(false, 100.0f32, -53.7f32), w126 => (-87.70f32 * -19.711f32) }) as i32) < ('b127: { if (((v3 & 127i16) * ((v3 ^ 0b1000101i16) & 127)) >= v3) { break 'b127 (1324996259i32 % ((68i32 & 1_073_741_823i32) + 1)); } { let b128: i32 = 98i32; (b128 ^ (match k2 { 1102439433u32 => -1_956_589_978i32, _ => 25i32 })) } }))) {
                                            continue;
                                        }
                                        let mut v130: u16 = ((0x8 | 32768) - ((pick(matches!(i12, -8914280842216564360 if ((match k2 { 1 => -11isize, 34 => 5isize, 16_642_157u32 if ((if ((if (false == false) { 88.907f64 } else { -257497.49021f64 }) != -63.452) { 22339i16 } else { v3 }) >= 0x81) => (21isize | (v1 as isize)), _ => 15isize }) == -282623741)), (sub_u64(pick::<u64>((88u8 != 69), pick::<u64>(true, v88.0, v88.0), v88.0), (match i12 { -9_223_372_036_854_775_808 => v88.0, 98i64 => v88.0, 0x19 => v88.0, 29i64 => v88.0, w132 => 13512825599576221584u64 })) as i64), (i12 & (match v1 { '\u{e9}' => pick::<i64>(false, i12, i12), w133 => i12 }))) as u16) & 32767));
                                    }
                                    println!("f1 {:+14} {:?} {:05} {:^8b}", p59, 0.47f32, (i32::make(22413) | ((0i32 & 1073741823) + ((('b134: { if (i12 > (i12 * i12)) { break 'b134 -1_967_887_663i32; } -944_138_527i32 }) & 524289i32) & 1073741823i32))), v67[(p59 as usize) % 654]);
                                    let mut v135: u64 = (65536.0f32 as u64);
                                }
                                let (v137, v138, v139): (u64, E0, u64) = ((18_190_374_145_302_885_146u64 ^ v88.0), E0::V1((51.724f32 * (pick((3307470731u32 != k2), (k2 ^ k2), pick(false, k2, k2)) as f32)), i12), (((((v88.0 | 9223372036854775808) - (62u64 & 9223372036854775807)) << ((2047usize & ((65usize | 2147483648) - (3usize & 2147483647))) & 63)) | 9223372036854775808) - (13u64 & 9223372036854775807)));
                            }
                            let mut v140: (&'static str,) = ("",);
                        }
                        let v141: u64 = 53;
                    } else if true {
                        println!("f1, {:?}, {:2}, {:^2b}", 0b1000100u64, i12, k2);
                    }
                }
                -83i8..=-19 if ((!matches!(i12, -9_223_372_036_854_775_808..8388608)) == (((-448_831_447i32 > 1_939_788_312i32) & (C0 == (match v3 { p60 => C0 }))) & (('b61: { if (77u8 <= 0x11) { break 'b61 0x2ei32; } i32::make(47617) }) >= (match v3 { 55 => 1_326_995_340i32, -17235 | 88 if true => 33i32, p62 @ -4..=73i16 => 1801954639i32, i16::MIN | -28_625i16 | -1 | 28_147 => 6i32, w63 => 255i32 })))) => {
                    match i12 {
                        p142 @ -1..=0b110101111010111000001111100010011111100001111100101110100110100 => {
                            match p142 {
                                _ if (k2 <= ((u32::make(81774) & 32767) * (k2 & 32767))) => {}
                                1_695_608_063_071_978_539..1_695_608_063_071_978_576i64 if (!(add_u64(17048256238485570086u64, 4084325109226327335u64) != 58)) => {
                                    match k2 {
                                        26 => {
                                            println!("f1 | {:?} | {:011}", v1, p142);
                                        }
                                        w145 => {
                                            if (((total(&C0[..]) / i12) & { let b146: i64 = -5502797470516064917i64; (b146 ^ 513i64) }) != (((((i12 & 14i64) & i12) >> p142) & 4611686018427387903) + (p142 & 4611686018427387903))) {
                                                panic!("boom 25");
                                            }
                                            let mut v147: u16 = div_u16((pick((C0 != C0), C0[(p142 as usize) % 6], C0[(v3 as usize) % 6]) ^ C0[3] ^ u16::make(27107) ^ (C0[(p142 as usize) % 6] << (pick(((3_212_051_633_951_505_446i64 == i12) & (C0 != [C0[(p142 as usize) % 6]; 6])), w145, k2) & 15)) ^ C0[(p142 as usize) % 6] ^ (first(&C0[..], ((99u16 & 127) * (C0[(w145 as usize) % 6] & 127))) | C0[1]) ^ (C0[(i12 as usize) % 6] & ({ let b148: u16 = C0[1]; (b148 ^ 65535u16) } ^ C0[1])) ^ C0[(k2 as usize) % 6] ^ 14231u16 ^ 43_677u16 ^ C0[(i12 as usize) % 6] ^ (match v3 { _ => (C0[4] >> (C0[5] & 15)) })), C0[4]);
                                        }
                                    }
                                }
                                _ => {
                                    let mut v149: isize = ((85 & 1073741823) - ((49 & (0x37usize as isize)) & 1_073_741_823));
                                    println!("f1 | {}", '\u{1F600}');
                                }
                            }
                            let mut v150: u32 = k2;
                        }
                        -9_223_372_036_854_775_808..-1730118241927239217 => {
                            let v151: usize = { let b152: usize = (((68usize ^ 5usize) & 32767) * (C0.len() & 32767)); (b152 ^ (((((usize::make(76549) << ((63isize >> (2701714649155722122u64 & 31)) & 31)) | 0b10000000000000000000000000000000) - (2660237501usize & 2147483647)) >> (88u64 & 31)) ^ ((1941863434usize & 2147483647) + (((((95usize >> (2553606683usize & 31)) << (13u8 & 31)) | 2147483648) - (1usize & 2147483647)) & 2147483647)) ^ (67usize << (((v3 & 127) * (((v3 & 127) * ((0x319ai16 ^ v3) & 127i16)) & 127)) & 31)) ^ usize::make(57488) ^ 40usize ^ (81u64 as usize) ^ usize::make(46746) ^ (if (!(878568.96f32 < (-107446.562 + -59.414))) { 424770737usize } else { 0x2eusize }) ^ add_usize(((3449650693usize | 2147483648) - (2usize & 2147483647)), ((((1408188420usize % (1623127196usize | 1)) | 0x8usize) & 2147483647) + (53usize & 2147483647))) ^ usize::make(96430))) };
                        }
                        281_474_976_710_657..=2_642_487_772_797_159_235 => {}
                        9223372036854775799..9223372036854775807i64 => {}
                        w143 => {}
                    }
                }
                w64 => {}
            }
        }
    }
    (None,)
}

fn f2(mut a0: Option<u64>, a1: &'static str) -> Option<(u64, u16)> {
    if ({ let b1: i64 = (0x1681035243ac56d0i64 / ((1783875778215470974i64 & 4611686018427387903i64) + 1)); (b1 ^ 5_268_346_551_493_258_650i64) } <= ((9_223_372_036_854_775_807 << (0x39u64 & 63)) & (-(add_i64((match a0 { Some(p2 @ 11_721_088_316_150_983_632..=16_887_049_533_378_660_120) => 8i64, Some(_) => 61i64, _ => -3041609546560734720i64 }), 45i64) >> 1)))) {
        unreachable!();
    }
    let mut v4: u32 = u32::make(63409);
    let mut v5: S1 = S1(pick::<S0>((11i32 < pick((0.0f64 > -40.148), 2i32, i32::make(3106))), S0 { f0: ((-0.0 % 5.73e-62) / 6.524), f1: false }, S0 { f0: pick::<f64>((7611331859102232784u64 < ((8_445_767_856_882_272_171 & 9_223_372_036_854_775_807) + (82 & 9223372036854775807))), 0.1f64, ('b6: { if (v4 == v4) { break 'b6 ((-9.542f64 + 2.9e-126f64) * 7.40e43f64); } 2.0f64 })), f1: (((72i8 < { let b7: i8 = 81i8; (b7 ^ 0x18i8) }) & (!(!false))) || (v4 > v4)) }), pick((!((match v4 { 945006576..945_006_577 => 95u32, 2147483649u32 if (3i8 < i8::MAX) => v4, w8 => 39u32 }) <= u32::make(4867))), S0 { f0: ((match v4 { 95..=1083563207u32 => -170764.82f64, 79..91 => -76.15f64, 33..=39388854 => -24.269f64, 2 | 0b10111 | 4294967294 if (0b1001001usize <= 81) => pick(true, 13.211f64, 0.3f64), 76 if (!(false >= false)) => (192606.149262f64 % 405724.534489f64), w9 => 2.38e-67f64 }) / (pick::<f64>((false != true), pick(true, -762721.130089f64, -29.536f64), -80.156f64) / pick::<f64>(('\t' <= 'Q'), 382656.799034f64, (59.810f64 * 1.0f64)))), f1: pick(((2u32 % (v4 | 1)) < 4_294_967_295), false, false) }, S0 { f0: -25.92, f1: true }));
    if ((v5.0.f0 + (3.2e-112f64 % pick::<f64>(((-18i8 >= (15 >> (2u64 & 7))) || (v5.0.f0 == v5.1.f0)), pick((45u16 < C0[(v4 as usize) % 6]), pick::<f64>((-6_667_064_950_264_067_792i64 <= -9i64), (v5.1.f0 - 98.980f64), v5.1.f0), pick((0x1i64 >= 8095925673887979757), -8.426f64, (-v5.0.f0))), v5.1.f0))) > (pick((v5 == v5), ('b10: { if (((14706952148578700622u64 << (34usize & 63)) << (76i8 & 63)) == (if true { ((1778974115902847479u64 | 9223372036854775808) - (1100709503650850248u64 & 9223372036854775807u64)) } else { 60u64 })) { break 'b10 (-v5.1.f0); } ('b11: { if (-7isize == -704_578_382isize) { break 'b11 v5.1.f0; } v5.1.f0 }) }), v5.1.f0) * v5.1.f0)) {
        let mut o12: Option<u32> = Some(1);
        while let Some(n13) = o12 {
            o12 = if n13 == 0 { None } else { Some(n13 - 1) };
            let mut v14: i64 = ('b15: { if (27i64 == 0x5b) { break 'b15 ((v4.val() & 4611686018427387903) - (i64::make(22898) & 4611686018427387903)); } 74i64 });
            let mut o16: Option<u32> = Some(1);
            'l18: while let Some(n17) = o16 {
                o16 = if n17 == 0 { None } else { Some(n17 - 1) };
                if let Some(p19) = a0 {
                    let v20: i64 = { let b21: i64 = v14; (b21 ^ (v14 ^ ((v14 & 2147483647) * (v14 & 2147483647)) ^ total(&C0[..]) ^ { let b22: i64 = v14; (b22 ^ (build::<Pair<usize>>(801) & v14)) } ^ 99i64 ^ -8429438160668759822i64 ^ ((((-(0x5fi8 >> 1)) as i64) & 2147483647) * (((v14 & 2147483647) * (v14 & 2_147_483_647)) & 2147483647)) ^ (match p19 { p23 @ 1125899906842625..=6_003_933_768_068_958_378 => v14, p24 @ 97..=10_069_416_112_240_623_849 => (both(&p24, &n17) ^ v14), p25 @ 2612348147641720279..=8576901532653803361u64 => v14, p26 @ 2199023255553..=13_877_674_413_481_754_112 => v14, w27 => (&p19).val() }) ^ v14 ^ div_i64((((v14 >= v14) ^ v5.1.f1) as i64), ((v14 & 4_611_686_018_427_387_903) - (v14 & 4611686018427387903))))) };
                }
                let mut v28: i16 = (match v14 { 89 => ((((!(((9458069671795354468u64 & 9_223_372_036_854_775_807) + (16u64 & 9223372036854775807)) as i16)) & 16383i16) + (('b30: { if ((0x8i8 < -77) != v5.0.f1) { break 'b30 pick((v5.1.f1 || v5.0.f1), i16::make(18649), ((97i16 & 16383) + (-18315i16 & 16383))); } ((0x1i16 & 127) * ((!17i16) & 127)) }) & 0x3fff)) % (((((-19i16 & 127) * ((((0x3ffi16 & 16383) - (-14_816i16 & 16383)) ^ pick(v5.0.f1, 0x2ei16, i16::MIN)) & 127)) ^ (!(6710i16 & ((-20i16 & 16383i16) + (86i16 & 16383))))) & 16383) + 1)), 2997714664172015305..2_997_714_664_172_015_351 => ((false as i16) & (match n13 { 36..=47 => (if (true & v5.1.f1) { pick::<i16>(v5.0.f1, 12i16, 26i16) } else { (511i16 | 0x52a8i16) }), 2123933010..2_123_933_023u32 => 86i16, 37u32..86 => ('b32: { if (v5 != v5) { break 'b32 -21620i16; } (match n13 { 0b0u32 => 2047i16, _ if (1973577798i32 > { let b33: i32 = 86i32; (b33 ^ ((1_593_293_820i32 & 1073741823i32) + ((39213247isize as i32) & 1073741823))) }) => 3i16, p34 @ 87..=90 => 2231i16, 38u32 | 50 | 0b1010110 | 1073741823u32 => 60i16, w35 => 16360i16 }) }), 86u32 | 2340479491 | 4037269936 => 43i16, _ => 6i16 })), -18 | -16i64 | 18 => (((match n17 { 0..4 if ((6u64 | (4763914369910536216u64 | (8923628673885433921u64 & 0x3982ecd967d71d2cu64))) <= (16 & ((0b1000000111111000111011010101100000011011010010100110011100001000 & u64::make(95985)) ^ 12))) => { let b37: i16 = ((-28_683i16 & 127) * (55i16 & 127)); (b37 ^ ((-27127i16 & 16383) + (16_046i16 & 16383))) }, _ => -4i16 }) & 16383i16) - (-14i16 & 16383)), -10 => (i16::make(97885) >> (first(&C0[..], (60u16 / (C0[(v4 as usize) % 6] | 1))) & 15)), _ => ((1262413147isize << (28i32 & 31)) as i16) });
            }
            if (((u8::make(9575) as char) == pick::<char>(v5.0.f1, '\u{3bb}', pick::<char>((n13 > ((0x50c88350 & v4) & n13)), '\u{3bb}', '\\'))) | ((((((16_777_216usize & 2147483647) + (16_777_217usize & 2147483647)) | 2147483648) - (560283634usize & 2147483647)) & (((2661969612usize & 32_767) * ((usize::make(4885) << (-20i16 & 31)) & 32_767)) >> (v14 & 31))) > C0.len())) {
                for i38 in 0..C0.len() {
                    if (99i8 > -4) {
                        return pick::<Option<(u64, u16)>>((a0 == a0), Some(pick(((match i38 { 0x0..73 if (12u64 != ((44 | 9223372036854775808) - ((((187595.0f32 * -534032.0f32) as i32) as u64) & 9223372036854775807))) => 9_360_523_886_889_431_918u64, 0x47..=0x37cc158c => 0b0u64, 4294967294 => 5464048364928968827u64, _ => 91u64 }) < (11031589682575185413 | pick(v5.0.f1, 6327983729938917445u64, 96u64))), (((0u64 | 9223372036854775808) - (('b40: { if v5.1.f1 { break 'b40 (41u64 | (75u64 << (27u8 & 63))); } 47u64 }) & 9223372036854775807)), (C0[(n13 as usize) % 6] % (C0[4] | 1))), (if v5.0.f1 { (if (false != true) { (if v5.0.f1 { ((((18276160888968945175u64 & 9223372036854775807) + (67u64 & 9223372036854775807)) % (pick::<u64>((1u64 != 67), (((18446744073709551614u64 | 9223372036854775808u64) - (15u64 & 0x7fffffffffffffff)) % (4_422_805_524_692_987_874u64 | 1)), 17u64) | 1)), C0[(v14 as usize) % 6]) } else { (2448916389738934044u64, (C0[(n13 as usize) % 6] << (-14isize & 15))) }) } else { ((((match v4 { 0u32..22 => 9_007_199_254_740_993u64, p41 @ 3_892_269_683..=0xfffffffe if (v5 == S1(S0 { f0: (v5.0.f0 % ((n13 as f64) / pick((v5.1.f1 & v5.1.f1), -47.364f64, pick(v5.1.f1, v5.1.f0, v5.1.f0)))), ..v5.0 }, S0 { f0: pick((matches!(v4, 28u32..31) || (!(match v14 { -2_986_061_558_938_845_878i64 => true, _ => false }))), (v5.1.f0 + v5.1.f0), pick::<f64>((match p41 { 2180171328u32..=3_371_093_519 => true, _ => false }), v5.1.f0, 979707.4265f64)), ..v5.0 })) => 65u64, 2912581300 => 9940709342661660946u64, w42 => 16788611411829784496u64 }) | 10222504888747290176u64) ^ (0b11u64 | (40u64 & u64::make(85954)))), ('b43: { if ((!(36u16 != C0[3])) != (!(-1_566_757_885_962_934_882i64 < v14))) { break 'b43 C0[(v4 as usize) % 6]; } ('"' as u16) })) }) } else { ((if (((-75.443f32 + 612955.0f32) <= pick(v5.1.f1, -79.14f32, 5.67e15f32)) || (0x29u64 <= (65 / (18228684839796540770 | 1)))) { pick::<u64>((!(false == true)), 12492692052891858636u64, (((219u8 as u64) & 2_147_483_647) * (0xc744b363e1f59d2eu64 & 2_147_483_647u64))) } else { div_u64(((86u64 & 2_147_483_647u64) * ((if false { 0x3u64 } else { 59u64 }) & 2147483647)), (18u64 & 96u64)) }), C0[i38 % 6]) }))), None);
                    }
                    println!("f2{}{:?}", a1, v5);
                    let v44: u64 = a0?;
                }
            } else if (((0b10101100000110001001001011000000usize as u32) != (n13 ^ v4)) || (pick(((pick::<f64>(true, v5.1.f0, v5.0.f0) == (2.0f32 as f64)) == (((-1031247584i32 & 1073741823) + (-17i32 & 1073741823)) != 0)), pick((67i32 != 10), ((match v14 { -9223372036854775808 | -8734548862414895144 | 576460752303423489 | 773837737945721203i64 => v5.1.f0, 0..=i64::MAX => v5.0.f0, -9072034142939088986 => v5.1.f0, _ => v5.0.f0 }) / v5.1.f0), (v5.1.f0 - 1.66e-185f64)), ((if (8_122_002_679_814_601_866i64 != v14) { 417551.3414f64 } else { 0.0f64 }) % v5.1.f0)) < ((match a0 { p46 if (((!pick((!v5.1.f1), -32767i16, ((-16_108i16 & 127) * (0i16 & 127)))) < 4) == ((matches!(p46, None) == matches!(n13, 0b111111111111111111111011000..134217728)) & v5.1.f1)) => 584806.5f64, None => v5.1.f0, w47 => (if true { v5.0.f0 } else { 0.0f64 }) }) * (0x22u16 as f64)))) {
                let mut v48: u16 = ({ let b49: u16 = (99u16 ^ (pick((v5.0.f1 >= v5.1.f1), 50_137u16, first(&C0[..], C0[(v14 as usize) % 6])) | u16::make(56688))); (b49 ^ C0[(v4 as usize) % 6]) } ^ { let b50: u16 = 0x9d49u16; (b50 ^ (((if a1.is_empty() { ((-3isize / ((129isize & 1073741823) + 1)) as u16) } else { (C0[(v4 as usize) % 6] & (1966892295isize as u16)) }) | 32768) - (((u16::make(20401) | 32768) - (u16::make(89978) & 32767)) & 32767))) } ^ first(&C0[..], (0x43i8 as u16)) ^ (((C0[(v14 as usize) % 6] & C0[(v4 as usize) % 6]) & 32767) + (('b51: { if (v5.1.f0 >= 359084.6762) { break 'b51 ((C0[1] | 11u16) % (C0[(n13 as usize) % 6] | 1)); } C0[(n13 as usize) % 6] }) & 32767u16)) ^ (((65394 | 32768) - (pick::<u16>(v5.1.f1, ('b52: { if (1i32 == -1501775159) { break 'b52 C0[(n13 as usize) % 6]; } (C0[(v4 as usize) % 6] & 65534u16) }), (C0[(v4 as usize) % 6] >> (((C0[(v14 as usize) % 6] & 32767) + (1u16 & 32767)) & 15))) & 32_767)) & (C0[3] ^ (((C0[(v4 as usize) % 6] & 32767) + ({ let b53: u16 = C0[(v14 as usize) % 6]; (b53 ^ C0[(v14 as usize) % 6]) } & 32767)) ^ (((C0[(n13 as usize) % 6] | 32768) - (C0[(v4 as usize) % 6] & 32_767)) ^ C0[(n13 as usize) % 6])))) ^ (C0[(v14 as usize) % 6] << ((((u32::make(80947) & 2147483647) + (((div_u32(n13, n13) & 32_767) * (n13 & 32_767)) & 2147483647)) / ((v5.1.f1 as u32) | 1)) & 15)) ^ C0[(v4 as usize) % 6]);
                let mut v54: S0 = v5.0;
            }
        }
    } else if (('b55: { if (v5 == v5) { break 'b55 0b1010101usize; } 1258873233usize }) > ((((pick::<usize>((0u64 <= 0u64), (0x4c857ad1usize % (8usize | 1)), 50usize) & 32767) * ((0b101110 / (usize::make(25734) | 1)) & 32767)) << (((8117982966328174612i64 & 4611686018427387903i64) - ((&v4).val() & 4611686018427387903i64)) & 31)) / ({ let b56: usize = pick((v4 > ((v4 & 0b1111111111111111111111111111111) + (4096 & 2147483647))), ((-4527079440823311025i64 << (26u64 & 63)) as usize), 262145usize); (b56 ^ 35usize) } | 1))) {
        if let Some(p57) = a0 {
            let v58: E1 = E1::V1 { x0: ((369747134 & 1073741823) - (i32::make(9083) & 1073741823)), x1: { let b59: u64 = 3949595721387744718u64; (b59 ^ p57) } };
            match &C0[..] {
                [p60, _, 0xc..0x2bu16, p61] => {
                    let mut v63: u16 = first(&C0[..], ((11u16 & 127) * (*p60 & 127)));
                }
                [_, r62 @ .., 2653..2687] => {
                    println!("f2 {:?} {:o} {:_>8} {:?}", (-14i8 & (((78i8 << (98u8 & 7)) & 63) + (-96i8 & 63))), (C0[(p57 as usize) % 6] >> (((0x46i8 & 63) - (2i8 & 63)) & 15)), a1, r62);
                }
                _ => {
                    match a0 {
                        None => {
                            let v65 = (0x8u8 as i32);
                        }
                        w64 => {
                            println!("f2 | {:?}", C0);
                            if (0x1isize >= ((((((-747489596337414925i64 & 4611686018427387903i64) - (736_012_480_602_096_648i64 & 4611686018427387903)) >> ((-3941604195379776962i64 as u64) & 63)) as isize) >> (('b66: { if (!((p57 * 3813688515172091731u64) > (48 << (0b111011usize & 63)))) { break 'b66 ((match a0 { Some(_) => p57, Some(p67) => p57, Some(0..0x10d05a2807c491c1) => p57, _ => p57 }) << (pick((0.1f32 > -1.889f32), u8::make(82279), u8::MAX) & 63)); } p57 }) & 31)) & ((!isize::make(94550)) % ((((47isize & 1073741823) - (((-2_045_809_324 & 1073741823isize) + (((-14807i16 as isize) << (95u8 & 31)) & 1073741823)) & 1073741823)) & 1_073_741_823) + 1)))) {
                                let mut v69: i32 = ((((95 ^ i32::make(83544)) & 1073741823) - (((17592186044416i64 as i32) >> (((pick::<i16>((a0 == w64), mul_i16(16384i16, -1i16), 0x25i16) / (((!i16::make(32434)) & 16383) + 1)) & (57i16 | ('b70: { if (true || v5.1.f1) { break 'b70 2i16; } ((1i16 & 127) * (-16_368i16 & 127)) }))) & 31)) & 1073741823)) | (1216281208 >> (((C0[(v4 as usize) % 6] & 127) * ((u16::make(79931) ^ (((0b100000000000000u16 & C0[(p57 as usize) % 6]) % (C0[0] | 1)) >> (2538133909usize & 15))) & 127)) & 31)));
                                println!("f2 | {:?} | {:?}", 63_692u16, 13i16);
                            }
                        }
                    }
                }
            }
            let mut v71: bool = v5.0.f1;
        }
        if (match v4 { 50 | 4294967294 => true, _ => false }) {
            unreachable!();
        }
    } else {
        println!("f2{:?}{:?}{:?}", a0, a0, C0);
    }
    let mut v72: bool = v5.0.f1;
    let v73: i32 = -14;
    fn l74(x0: u16, x1: i64, x2: u16, x3: u16) -> f32 {
        (((71u32 | pick::<u32>((!(C0 == [C0[(x1 as usize) % 6], (match x2 { 0xa4ce..42215 => (26u16 ^ u16::make(7922)), 2u16 | 11 | 97 => u16::make(6763), 7u16 if (false <= pick::<bool>(((80.743f32 + pick(false, -28.286f32, 5.80e-17f32)) <= (1.5e-3 / 70.467)), pick::<bool>(((3i8 == 62i8) ^ (true && true)), true, pick((10isize <= -2047294201), (C0 == [((((0x64isize ^ -1isize) << ((1073741825u32 % (3620730452u32 | 1)) & 31)) % (({ let b75: isize = -2147483647isize; (b75 ^ -5isize) } & 1073741823) + 1)) as u16), { let b76: u16 = C0[(x3 as usize) % 6]; (b76 ^ u16::make(59398)) }, C0[(x0 as usize) % 6], u16::make(5083), ((((80u16 | 32768) - (first(&C0[..], 0x9u16) & 32_767)) & 127u16) * (((x3 | 32768) - (u16::make(90947) & 32767)) & 0b1111111)), (match x1 { 54 => x2, -9223372036854775807 if (((i16::make(47402) & 0b11111111111111) - ((30i32 as i16) & 16_383)) >= (((-28189 / ((20826 & 16383) + 1)) & 16383) - ((((100i16 % ((-13_621 & 16383i16) + 1)) & 16383i16) + (pick((false < false), pick(true, 10_630i16, -12420i16), -6i16) & 16383)) & 16383))) => ('b77: { if (false & true) { break 'b77 x2; } C0[(x3 as usize) % 6] }), _ => x0 })]), false)), (mul_u16(x0, x2) > ((pick(false, x2, x0) | 32768) - ((if false { 54u16 } else { x3 }) & 32767))))) => (first(&C0[..], C0[(x1 as usize) % 6]) | first(&C0[..], x0)), 26014 => C0[(x0 as usize) % 6], 0..0b101u16 if (i64::make(83711) != x1) => ((x0 ^ C0[5]) | 13482u16), w78 => first(&C0[..], w78) }), ((pick::<u16>(false, ((x0 | 32768) - (C0[(x3 as usize) % 6] & 32767)), x0) | u16::make(97204)) & x0), first(&C0[..], (u16::make(15161) << (16_873_577_359_619_359_135u64 & 15))), x3, x3])), 76u32, 4_294_967_294u32)) >> ((isize::make(79551) | ((isize::make(72515) & 32767) * (1isize & 32767))) & 31)) as f32)
    }
    match v4 {
        p79 @ 0x3d..=3137947493u32 => {
            if (match v4 { 0..14 => true, _ => false }) {
                let v81: K0 = K0::V1;
            } else if false {
                let mut v82: [u64; 154] = [12_943_006_123_709_203_795u64; 154];
            } else {
                let mut k83: u32 = 0;
                let v84: i32 = loop {
                    k83 += 1;
                    if k83 > 3 {
                        break 0x4ai32;
                    }
                    let v85: u64 = ((pick(((v5.0.f1 != false) && ((C0[5] >> (('b86: { if (66i8 > 5i8) { break 'b86 usize::make(23368); } 2815007363usize }) & 15)) >= pick::<u16>(((32769usize < 1256525762) && (!v72)), { let b87: u16 = C0[(p79 as usize) % 6]; (b87 ^ ((29u16 | 32_768) - (C0[(v4 as usize) % 6] & 32767))) }, C0[(v4 as usize) % 6]))), 20u64, u64::make(4580)) & 9223372036854775807) + ((63 ^ (((((0x4c & 2_147_483_647) * ((0x62u64 & 7192775119320989763) & 0x7fffffff)) >> (74i16 & 63)) | 9223372036854775808) - (0 & 9223372036854775807)) ^ pick::<u64>((a1 != "back\\slash"), 44u64, (('~' as u64) << ((-5_253_373_256_246_134_275i64 % ((65_535i64 & 4611686018427387903) + 1)) & 63))) ^ ((89 & 81u64) >> (('b88: { if ((0i8 & -3i8) > add_i8(11i8, 127i8)) { break 'b88 (80i32 | v73); } 44i32 }) & 63)) ^ (13_208_342_950_120_468_076 >> (first(&C0[..], first(&C0[..], 32_769u16)) & 63)) ^ (((10u64 & 2147483647) * ((((65 / (15882844557926991160 | 1)) & 9223372036854775807) + (27u64 & 9223372036854775807)) & 2147483647)) & u64::make(58723)) ^ (12_652_308_410_273_347_907 >> (-426_538_940i32 & 63)) ^ 0x1 ^ pick((match p79 { 65535..65_537 => true, _ => false }), 5613790659178170352u64, 17695624314938331089u64) ^ u64::make(83360) ^ u64::make(85618) ^ 43) & 9_223_372_036_854_775_807));
                    let mut o89: Option<u32> = Some(5);
                    while let Some(n90) = o89 {
                        o89 = if n90 == 0 { None } else { Some(n90 - 1) };
                        println!("f2, {:#03X}, {}", n90, (if (((false != (a1.is_empty() & (512i16 != 11))) || (-27.946f32 == (v85 as f32))) >= v5.0.f1) { v5.0.f0 } else { (v5.1.f0 * (v5.1.f0 as f64)) }));
                        match v73 {
                            155709298..155709345 => {}
                            -15 if (a1 == a1) => {
                                println!("f2 {:08} {v73}", n90);
                            }
                            41..=65 => {}
                            w91 => {}
                        }
                        let mut v92: f64 = (((((('b93: { if (false ^ v5.1.f1) { break 'b93 15isize; } 396221875isize }) << ({ let b94: usize = (0usize & 77usize); (b94 ^ ((0x1fusize | 2147483648) - (60usize & 2147483647))) } & 31)) & 32767) * (pick((u64::make(37567) <= ((v85 & 2147483647u64) * (v85 & 2147483647))), -1isize, -1117159460isize) & 32767)) as f64) + (((((v5.1.f0 * v5.0.f0) + 16777217.0) % (match a0 { _ => v5.0.f0 })) / v5.0.f0) + (match a0 { None => (match p79 { p96 => v5.1.f0 }), Some(49..=90) if false => pick((-9223372036854775808i64 == 73), (-v5.1.f0), (v5.1.f0 - v5.0.f0)), None => ((v85 ^ v85) as f64), None => (pick(v5.1.f1, -55466.0f64, v5.1.f0) / (v5.0.f0 * v5.1.f0)), Some(0) => v5.0.f0, _ => ((27i16 as f64) % 1.53e-144f64) })) + pick::<f64>(((8.577f32 / (if (117i8 >= 71) { (if v5.0.f1 { 802833.64488f32 } else { -35.49f32 }) } else { 100.0f32 })) > pick((v85 >= v85), pick::<f32>((n90 <= p79), (if v72 { 189746.674127f32 } else { 83.832f32 }), -579800.8611f32), (-920526.77057f32 + 63.273f32))), -81.785f64, v5.0.f0) + 14.218 + v5.0.f0 + v5.0.f0);
                        print!("f2 {} {:#x}\n", v4, n90);
                    }
                };
                match C0 {
                    [_, _, p97, .., 0..0x7, _] => {
                    }
                    [p98, _, .., 63273u16, _] => {
                    }
                    _ => {
                        match &C0 {
                            [p99, _, _, p100, _, p101] => {
                                let mut v106: u64 = (u64::make(85675) % ((pick(((31u32 >= k83) | ((903197.4737f64 != v5.0.f0) ^ (v84 > (v73 >> (83usize & 31))))), '0', 'z') as u64) | 1));
                            }
                            [p102, p103, p104, _, _, p105] => {
                                let mut v73: usize = (0x2 ^ { let b108: usize = 4_130_452_778usize; (b108 ^ ((-5550580769900656058i64 as usize) & ((pick::<usize>((v5.0.f0 < v5.1.f0), 1_310_440_475usize, usize::make(83115)) & 32767) * (3936166470usize & 32767)))) } ^ ((usize::make(49445) | 2147483648usize) - (29 & 2147483647)) ^ 58 ^ ((0u8 ^ (239u8 | 46u8)) as usize) ^ (match v73 { 28 | 62i32 | 89 if (v5 == v5) => 394845098usize, p109 @ 0xc..=44 => 1023usize, w110 => (v84 as usize) }) ^ ((93 & 0x7fffffffusize) + (usize::make(55923) & 2147483647)));
                                let mut v111: i8 = pick::<i8>(v5.0.f1, (a1.is_empty() as i8), ((if ((i32::make(23542) ^ (!((-1_729_938_634i32 & 32767) * (0x7fffffffi32 & 32767)))) <= v84) { (-5i8 >> ((C0[v73 % 6] >> (9227556293294121669u64 & 15)) & 7)) } else { (((22i8 / ((pick::<i8>((!v5.0.f1), (if v72 { -9i8 } else { -8i8 }), pick(v5.1.f1, 28i8, 33i8)) & 63) + 1)) & 63) - (62i8 & 63)) }) | (-10i8 ^ (!((47i8 & 63) + (((pick::<i8>(false, 5i8, 70i8) & 7) * (16i8 & 7)) & 63))))));
                            }
                            _ => {
                            }
                        }
                    }
                }
                let v112 = K0::V0;
            }
        }
        683596971 | 3980039028 => {}
        0..256 => {
            if let None = a0 {
                match v73 {
                    3i32 => {
                        let mut v113: [usize; 3] = [{ let b114: usize = (((613754845usize / ((4212014099usize & 91usize) | 1)) & 32767) * ((86usize / ({ let b115: usize = 107782354usize; (b115 ^ 1usize) } | 1)) & 32767)); (b114 ^ (i8::make(32257) as usize)) }, 98usize, 49usize];
                    }
                    4i32 => {}
                    5 => {
                        if let Some(76) = a0 {
                            if (('b116: { if (((47i8 >> (78u64 & 7)) > ((9 & 63) - ((0x73i8 ^ 1) & 0x3f))) && (v72 <= true)) { break 'b116 -4607358519632538939i64; } Val::val(&v72) }) > (((81 ^ (((-9034903412013142925 & 4611686018427387903) + (9_223_372_036_854_775_807 & 4611686018427387903)) & -5477365154246971520)) & 10i64) / (((('b117: { if ((!69i64) != (9007199254740991 / (((&v5).val() & 4611686018427387903) + 1))) { break 'b117 (-2.5e3f32 + -72.813f32); } 4.55e-19f32 }) as i64) & 4611686018427387903) + 1))) {
                                let mut v118: i32 = (((((i16::make(92876) >> (C0[2] & 15)) as i32) & mul_i32(v73, (((0x401bcef3i32 ^ ((v73 & 1073741823i32) - (0x663aa60ai32 & 1073741823))) & 1073741823) - (v73 & 1073741823i32)))) & 1073741823) - ({ let b119: i32 = 0x5i32; (b119 ^ ((127i32 & 32767) * (v73 & 32767))) } & 1073741823));
                            } else {
                                if matches!(v4, _ if (match v73 { 13i32..43 => true, _ => false })) {
                                    match v73 {
                                        p120 @ 47..=i32::MAX => {
                                            let v4: bool = pick::<bool>((4826i16 > i16::make(26310)), (((((v73 as u8) & 127) + (0x84u8 & 127)) < 26) ^ ((a1 == "") == ((pick((50.623f64 <= v5.1.f0), pick(v5.1.f1, v4, v4), pick(false, 1012534694u32, 43u32)) % (('b124: { if (p120 > p120) { break 'b124 76u32; } v4 }) | 1)) <= v4))), v5.1.f1);
                                        }
                                        4_194_304 => {}
                                        2061617324 => {}
                                        p121 @ -1213438265..=32 => {}
                                        -830005443..=1438967302 if false => {}
                                        _ => {}
                                    }
                                } else if (-2730640413780979413i64 < total(&C0[..])) {
                                }
                            }
                        }
                    }
                    6 => {}
                    7 => {}
                    _ => {}
                }
            }
        }
        7u32..=3408525243 => {}
        7u32 | 65 | 919975640 if v5.0.f1 => {}
        _ => {}
    }
    None
}

fn f3() -> E1 {
    let v1: [u32; 439] = [295616003u32; 439];
    let mut v2: usize = (389344566 % ((0x2001 / (36 | 1)) | 1));
    let mut v3: i64 = -2991393386170792799;
    match v3 {
        -1..=3_303_087_206_463_866_371 if (0.1f64 > -564659.8864) => {
            let mut o5: Option<u32> = Some(0);
            'l7: while let Some(n6) = o5 {
                o5 = if n6 == 0 { None } else { Some(n6 - 1) };
                let mut v8: i16 = 0x26d5;
                let mut k9: u32 = 0;
                'l10: while k9 < 2 {
                    k9 += 1;
                    print!("f3 {} {:+} {:?}\n", v2, v1[(k9 as usize) % 439], C0);
                    let mut v11: u32 = (u32::make(87709) | ((((n6 & 2147483647) + (k9 & 2147483647)) & 32767u32) * (k9 & 32767)));
                    let v12: E1 = E1::V2(-2_147_483_647i32);
                }
                let mut v13: [u64; 642] = [u64::MAX; 642];
            }
        }
        6955430700722465945i64 if (2090018259i32 >= 1_073_741_823) => {
            println!("f3 {v2:o}");
        }
        -3023991257115339733..=69 => {}
        -4_007_067_093_729_096_002i64 => {
            let v14: char = '\u{7f}';
            let v15: u64 = 5;
        }
        w4 => {
            match v2 {
                0x3 => {}
                4 => {
                    let v16: i64 = (((v3 & ((({ let b17: i64 = v3; (b17 ^ w4) } ^ sub_i64(v3, (w4 ^ (if true { 47i64 } else { w4 })))) & 2147483647) * ((pick((u16::make(6393) >= C0[(w4 as usize) % 6]), w4, (0i64 / (((1i64 & w4) & 4611686018427387903) + 1))) & (total(&v1[..]) >> (1025usize & 63))) & 2147483647))) & 4611686018427387903) + ((i64::make(89609) ^ w4 ^ { let b18: i64 = (-5i8 as i64); (b18 ^ (-(v3 >> 1))) } ^ (!v3) ^ ((v3 & 4611686018427387903i64) - (('b19: { if (1822649203706999309u64 == 1) { break 'b19 824904751084941861i64; } (-(61i64 >> 1)) }) & 4611686018427387903)) ^ (v3 / ((v3 & 4611686018427387903) + 1)) ^ add_i64(w4, (9_293_649_341_618_558_499u64 as i64)) ^ ((w4 & 2147483647) * ((9223372036854775806 ^ v3) & 2147483647))) & 4611686018427387903));
                }
                5 => {
                    let mut o20: Option<u32> = Some(2);
                    while let Some(n21) = o20 {
                        o20 = if n21 == 0 { None } else { Some(n21 - 1) };
                        let mut v22: Option<u64> = (if matches!(w4, 15 | 35i64) { Some(0b10010101100100100110000010000111010111011100010011001000011u64) } else { Some(((((11506550032695441059u64 & 2147483647) * (15952353621793260080u64 & 2147483647)) & 0b111111111111111111111111111111111111111111111111111111111111111) + (pick((pick(true, true, true) >= true), 0u64, 1u64) & 9223372036854775807))) });
                        let v23: i32 = (if (w4 <= -6546324212913022374) { ((((73i32 / ((8i32 & 1073741823) + 1)) & 1073741823) - (((add_i32(-274_642_045i32, 0x271b7f16i32) & 1073741823) + ((build::<u64>(253) as i32) & 1_073_741_823i32)) & 1073741823)) ^ ((90i32 & 1_073_741_823) - (-605_789_395i32 & 1073741823)) ^ 896586748i32 ^ ((-1490313256i32 & 0x7fff) * (i32::make(72776) & 32767)) ^ (((((mul_i32(255i32, -10i32) & 1073741823) + (0b1001110i32 & 1073741823)) | (29i32 ^ (-13i32 | -1182167953i32))) & 32767) * (i32::make(6458) & 32767)) ^ 45i32 ^ 536870912i32 ^ 167940137i32 ^ 98i32) } else { (if (((-379712102isize & 1073741823) - ((('b24: { if matches!(w4, -9_223_372_036_854_775_808i64..26 if ((-(((w4 & 0x3fffffffffffffff) + (v3 & 4611686018427387903)) >> 1)) >= (-(i64::make(18700) >> 1)))) { break 'b24 8388608isize; } (-(-1isize >> 1)) }) % ((0x0isize & 1073741823) + 1)) & 1073741823)) <= 43) { 1_048_577i32 } else { 0xfi32 }) });
                        match v23 {
                            1i32 => {}
                            2 => {}
                            3i32 => {
                                let mut v25: Option<i16> = None;
                                let mut v26: &'static str = "quote\"q";
                            }
                            4i32 => {
                                v3 = (&v3).val();
                                let mut v27: char = ((0x38u8 / (((202u8 & 127) + (0b10111110u8 & 127)) | 1)) as char);
                            }
                            5i32 => {
                                let v2: u64 = pick::<u64>((67u64 < 44), (((0x2ai8 & 0x7ei8) % (((match v3 { -9_223_372_036_854_775_808..0x7fffffffffffffff => 0i8, 6848607135640845945 => -16i8, p29 => i8::make(61848) }) & 63) + 1)) as u64), ((0x9u64 & 2147483647u64) * (('b30: { if ((!(match v22 { None => true, _ => false })) ^ ((pick(true, 8.67e142f64, 198863.86f64) % (765834.50635f64 - 4.41e-143f64)) == (-9.64e167))) { break 'b30 ('b31: { if ((C0 != C0) && (match v22 { Some(_) => true, _ => false })) { break 'b31 ((10_449_308_970_262_030_292u64 & 2_147_483_647) * (pick::<u64>((true != false), ((0x1fffffffffffffffu64 | 9223372036854775808) - (15u64 & 9223372036854775807)), (match v23 { p32 @ 134217727..=1825959570 => 50u64, p33 @ 5..=62 => 0xb015461a46b24d44u64, p34 @ -18..=1 => 268435456u64, 13..=167549268 => 12_474_911_367_445_637_171u64, w35 => 8_432_114_791_703_420_874u64 })) & 2147483647)); } ((5540922278978722575u64 >> ((v23 as i64) & 63)) & 83u64) }); } (0xe8u8 as u64) }) & 2147483647)));
                            }
                            6i32 => {
                                if ((((202u8 | 128) - (13u8 & 127)) == 17) && (false != true)) {
                                    break;
                                }
                                let mut v36: u64 = (2 & (add_u64(57u64, (0b110100u64 | 144_115_188_075_855_871u64)) | (u64::make(60199) ^ 14_858_810_582_994_989_300u64)));
                            }
                            7i32 => {
                                let v37: E1 = E1::V1 { x0: pick::<i32>((45i8 == 98), ((if (n21 == v1[272]) { pick(false, v23, v23) } else { v23 }) / ((v23 & 1_073_741_823i32) + 1)), pick::<i32>(((54u64 & 21u64) != 1u64), (((v23 & 1073741823) - (v23 & 1_073_741_823i32)) | ((v23 & 1073741823) - (v23 & 1_073_741_823))), ((42i32 / ((v23 & 1073741823) + 1)) - v23))), x1: add_u64(5_756_026_910_365_196_686u64, (0b1011010000110010111100000001010100100001011100000111000001111111u64 | ('b38: { if (!true) { break 'b38 u64::make(92935); } 9542765114396190099u64 }))) };
                            }
                            8 => {
                                match C0 {
                                    [_, _, .., 0x1, _, p39] => {
                                        if ((div_i64((pick((3u8 > 0x8), false, (0x2di8 > 127i8)) as i64), ((w4 | both(&v23, &w4)) ^ build::<i32>(811))) ^ v3 ^ (!(((9223372036854775806i64 % (((w4 ^ v3) & 4_611_686_018_427_387_903) + 1)) & 4611686018427387903) + (i64::make(16565) & 4611686018427387903))) ^ (v3 | v3) ^ -1i64 ^ ((add_i64(20i64, ((((w4 & 4611686018427387903) - (1i64 & 4611686018427387903)) & 4611686018427387903) + (((1i64 & 4611686018427387903) + (v3 & 4_611_686_018_427_387_903)) & 4611686018427387903))) & 4611686018427387903) - (v3 & 4611686018427387903))) < (Val::val(&v23) ^ w4 ^ (v3 / ((v3 & 4611686018427387903) + 1)) ^ v3 ^ (match v2 { 8388607 | 48345804 | 144_993_449 | 1928362091 => w4, 68..78 => ((0x4fi64 & 2147483647) * (sub_i64(34i64, v3) & 2147483647)), 3107876021 if (v1 != v1) => 728738399337531651i64, w42 => ('b43: { if (match v2 { 74 | 65536 | 2147483649 | 3282018900 => true, _ => false }) { break 'b43 ((v3 & 2147483647) * (w4 & 2147483647)); } (v3 ^ v3) }) }) ^ { let b44: i64 = ('b45: { if ((false > false) < false) { break 'b45 v3; } w4 }); (b44 ^ w4) } ^ (&v3).val())) {
                                            let t46: (S0, u8, E0) = (S0 { f0: 39.474, f1: pick(((i64::make(17149) == v3) && ((v1 == v1) != (!true))), (match v23 { 0b1011010..=378075106 => true, _ => false }), false) }, (true as u8), E0::V0(77u32, (v3 % ((w4 & 4611686018427387903) + 1)), ((((52 & 0x3f) + ((33i8 ^ (true as i8)) & 63)) & 63) + (22i8 & 63))));
                                            print!("f3 | {:?} | {:?} | {:#07x} | {}\n", C0, t46, v23, v1[(p39 as usize) % 439]);
                                        }
                                        let mut v47: u64 = ((((4194303 << (('b48: { if ((76.326f32 <= (44.859f32 + -28.578)) & (!(93.501f32 >= -1.0f32))) { break 'b48 build::<isize>(654); } (2_586_958_889_306_831_951i64 >> (0b111100011110111u16 & 63)) }) & 63)) / (((18110441319387946465u64 & 2147483647) * (((((((1_099_511_627_777 ^ 32) & 2147483647) * (pick(false, 7991959389492606155u64, 7631795874012609763u64) & 2147483647)) / (((1_152_921_504_606_846_975 | 9223372036854775808) - (11u64 & 9223372036854775807)) | 1)) | 9223372036854775808) - (pick((v1[335] > n21), pick::<u64>((match v2 { 10 | 0x1fff | 2545242127 => true, _ => false }), 91u64, 68u64), (28u64 & 17689089048277639957u64)) & 9223372036854775807)) & 2147483647)) | 1)) & 9_223_372_036_854_775_807u64) + ((pick((!(C0 == C0)), 0x1eu64, pick(matches!(v22, _), (((if (v1[v2 % 439] >= v1[(v3 as usize) % 439]) { 26u64 } else { (2u64 & 53u64) }) & 2147483647) * (7952322553009626485u64 & 2147483647u64)), div_u64(((1209223690173672385u64 | 9223372036854775808) - (66u64 & 9223372036854775807)), 12402291456797242395u64))) | sub_u64(add_u64(('b49: { if (v23 != v23) { break 'b49 (17u64 << (-1isize & 63)); } 1580580943893458599u64 }), pick(((!false) == (!true)), 23u64, 63u64)), 0x63u64)) & 9223372036854775807));
                                    }
                                    [42120u16..42135, _, p40, p41, _, 39 | 25686 | 56262] => {
                                        let v22: usize = usize::make(47934);
                                    }
                                    _ => {
                                    }
                                }
                                match v22 {
                                    Some(27) => {
                                        match C0 {
                                            [p52, .., 80] => {
                                            }
                                            _ => {
                                            }
                                        }
                                    }
                                    _ => {
                                        let t54: S3 = S3 { f0: pick::<Pair<bool>>((0x4bi16 >= (87 ^ pick(false, 79i16, -11835i16))), pick::<Pair<bool>>(({ let b53: u8 = 100u8; (b53 ^ 227u8) } > pick::<u8>(false, 7u8, 0x46u8)), Pair::new(true, matches!(n21, 5..=3_725_808_906)), Pair { a: matches!(v23, -1498256050..=-1i32), b: true }), Pair { a: true, b: false }), f1: [false, false, false] };
                                        print!("f3{:?}{:?}{:#o}\n", C0, t54, n21);
                                    }
                                }
                            }
                            9i32 => {
                                let v55: Result<[i16; 3], u8> = Ok([i16::MIN; 3]);
                            }
                            10 => {
                                let mut v56: usize = ((v2 / (((v2 & 32767) * (((v2 | ((v2 | v2) << (u64::make(35509) & 31))) | { let b57: usize = v2; (b57 ^ (((2348785136usize % (v2 | 1)) & 32767usize) * (v2 & 32767))) }) & 32767)) | 1)) << ((0x41u8 ^ (add_u8(172u8, ((33u8 & 127) + (0u8 & 127))) >> (w4 & 7)) ^ (0b1011110000000u16 as u8) ^ 97u8 ^ 4u8 ^ u8::make(45516) ^ 200u8 ^ u8::make(64003) ^ (((pick((134217728i64 == 92), false, pick::<bool>(false, true, false)) as u8) | 128) - (76u8 & 0b1111111)) ^ 233u8) & 31));
                                println!("f3 | {:>2} | {:>3$} | {v22:?} | {:.4}", ('b58: { if (first(&C0[..], u16::make(40399)) != 0x53) { break 'b58 v23; } pick(matches!(v22, Some(_)), (((v23 & 1073741823) + (i32::make(57925) & 1073741823)) & (((v56 ^ v56) as i32) << ((-(v3 >> 1)) & 31))), pick(((!(-219828.8f64 <= 31.599)) >= ('b59: { if (v1 != v1) { break 'b59 false; } (-97.674f64 == -23.249) })), ((-(v23 >> 1)) ^ v23), v23)) }), v56, (pick(((((0x62u8 ^ 86u8) & 127) + (226u8 & 127)) != 49u8), pick::<f32>(((53.832f64 < -78.998) & (v23 == v23)), ((-36.637f32 - 9.76e28f32) - -978404.6f32), 33.869f32), (85.697f32 * (pick(false, (0u64 as f32), (-84.545f32 + 949055.17612f32)) * -77.723f32))) + ((if (99i16 != (match v2 { 64usize | 2563192737 => 84i16, 1_507_105_032..=3881543687 if (((v56 ^ usize::make(77056)) <= (sub_usize(v2, v56) >> ((match v23 { -1809309347 => -17isize, i32::MIN..-2 => -1044672572isize, p60 => 507645487isize }) & 31))) <= (1.5e-3f64 < -153746.73769)) => -15058i16, p61 => 0i16 })) { -83.314f32 } else { (--663747.0f32) }) % pick((C0 != C0), (-pick((1u8 < 0x1), 23.784f32, -79.340f32)), (pick((v1 == v1), (1.5e-3f32 % -68.904f32), (-64.848f32 + 0.1f32)) / (39u8 as f32))))), 10usize);
                            }
                            _ => {}
                        }
                    }
                }
                0x6 => {
                    let v62: u64 = ((83.600f32 as u64) ^ (11704667763287751979 % (((2047 | 9223372036854775808) - (((0x4fe09f1b247c6820u64 | 9223372036854775808) - (1 & 9_223_372_036_854_775_807)) & 9223372036854775807)) | 1)) ^ sub_u64(0x48ad36c2eaa1c0fcu64, u64::MAX) ^ 4400952356167454501 ^ 12_468_343_834_180_752_215 ^ (24 % (('b63: { if (-11.113f64 != (pick::<f64>(true, -96.991f64, 73.938f64) * (0.3 * -100.336))) { break 'b63 58u64; } pick(true, 87u64, 8u64) }) | 1)) ^ u64::make(61913) ^ ((((((16059612288448806318 & 2147483647) * (((if true { 31u64 } else { 0x9u64 }) / (div_u64(8_143_614_400_715_712_754u64, 201737254315147639u64) | 1)) & 2147483647)) & 2147483647) * (u64::make(98236) & 2147483647)) | 9_223_372_036_854_775_808) - (u64::make(25996) & 9223372036854775807)) ^ mul_u64((1_312_848_115_603_331_841u64 & u64::make(20444)), 28u64) ^ (((((((99 & 2147483647) * (pick::<u64>(true, 0b1100011u64, 0x11u64) & 2147483647)) % (((98.254f32 + -223753.4212f32) as u64) | 1)) & 9223372036854775807) + (32 & 9223372036854775807)) & 2147483647) * (((9820623400573104517 & 9223372036854775807) + (u64::make(99922) & 9223372036854775807)) & 0x7fffffff)) ^ 15785677549249503470);
                }
                7 => {
                    match v2 {
                        0..usize::MAX => {}
                        0b10010001110111100100101101010101 => {
                            let v66: i16 = ((-1 & -23486) << (-1i8 & 15));
                        }
                        p64 if (((i32::make(20450) & 1073741823) - (sub_i32((!131073i32), i32::MIN) & 1073741823)) <= -611_929_047i32) => {}
                        0..26 if ((48u64 % ((16u64 >> (2i8 & 63)) | 1)) < 0x0) => {
                            match &C0 {
                                [p67, _, p68, 0x1b..62, p69, p70] => {
                                    if (((sub_i64(((v3 & 4611686018427387903) + ((match v3 { -4 => v3, -27..19 => w4, _ => (v3 >> (8796093022209u64 & 63)) }) & 4611686018427387903)), ((!(u64::make(3389) <= 34)) as i64)) & 4_611_686_018_427_387_903) + (v3 & 0x3fffffffffffffff)) > v3) {
                                        let v71: i64 = v3;
                                        match &C0[..] {
                                            [_, p72, r73 @ .., _] => {
                                            }
                                            _ => {
                                            }
                                        }
                                    }
                                }
                                _ => {
                                }
                            }
                        }
                        w65 => {
                            let mut v74: [S1; 2] = (match v3 { p75 @ -8_980_540_348_504_003_583i64..=7461841381321671121 => [S1(S0 { f0: ((((681674.97 * -404735.210105) / (4.7e190 * -17.909)) - -1.0) + (87.75 * pick::<f64>((-2045511181i32 == -410483966), 95.499f64, (v3 as f64)))), f1: true }, S0 { f0: ((--53.280) * (match w4 { -4492318389888494851i64 | 59 | 129i64 | 137_438_953_471 => (--952873.67f64), -3783067848350324544 => 21.827f64, -16 if (((if (false || (!false)) { -770307.0f32 } else { 63.532f32 }) >= -560988.0) || ((1.26e25f32 * 3.14159f32) >= ('b77: { if (1i32 > 367696666i32) { break 'b77 (1.284f32 / 1e-7f32); } 16777217.0f32 }))) => 39.506f64, 0x0..=9_223_372_036_854_775_807i64 => 9.61e-34f64, w78 => (8.47e36f64 / 0.3f64) })), f1: true }), S1(S0 { f0: ((if (v1 != pick::<[u32; 439]>(false, v1, v1)) { (0x32usize as f64) } else { ((0b1001110u64 | 2u64) as f64) }) * 861817.31583), f1: matches!(w65, 66 | 2_616_115_800usize if (-12i8 <= ((0b1100 & 0b111) * (38 & 7i8)))) }, pick::<S0>((25494i16 > i16::MIN), S0 { f0: ((('b79: { if (false & true) { break 'b79 (1e-7f64 + -513293.917f64); } (8.50e190f64 / -69.176f64) }) + -28.256) * pick((match v2 { 0xb8fc6db4usize => true, _ => false }), (if (1099511627775u64 >= 12054172220390914762) { 62.221f64 } else { -45.949f64 }), ((0.1f64 * 72.607f64) + (-805942.11332f64 - -53.977f64)))), f1: ((false == (v1 != pick::<[u32; 439]>(true, v1, [((v1[(v3 as usize) % 439] | 2147483648) - (v1[(v3 as usize) % 439] & 2147483647)); 439]))) == (true >= false)) }, S0 { f0: ((if (pick(true, 31u8, 0u8) <= 14) { 748698.374136f64 } else { (-486393.9f64 % (2.19e-24f64 % -456874.187f64)) }) % (-571000.218535 % pick((-1220625634i32 != -389377213), pick::<f64>(true, 55.444f64, 25.514f64), (65536.0f64 - 4.42e23f64)))), f1: true }))], 38 => [S1(S0 { f0: (-(v2 as f64)), f1: ('b80: { if matches!(v3, _) { break 'b80 (!((-1i16 > 14544) <= (true ^ true))); } true }) }, S0 { f0: (7.67e115 + (-(100.0 % (match v2 { 0x2d => 4.63e23f64, 0x25 => -84.304f64, _ => -657804.305f64 })))), f1: ((((i8::MAX & 63) + (48i8 & 63)) != (0x19 << (((0xc33e16153c17c175u64 & 2147483647) * (3u64 & 2147483647)) & 7))) == (!((-(-2147483647i32 >> 1)) <= add_i32(-16i32, -2147483647i32)))) }); 2], p76 => [S1(S0 { f0: pick((((-1isize != 91) & (38343u16 < C0[2])) == false), (if ((4.26e14f32 + 5.31e19f32) >= (5.51e5 + 14.898f32)) { (388233.81f64 % -97.597f64) } else { ((if true { 7.75e107f64 } else { 7.539f64 }) * -703180.3081f64) }), (444168.76f64 + ((-25957.52f64 / 25.251f64) / 5.90e-121f64))), f1: pick::<bool>(((-1211151636isize < (1078729867 % ((0 & 1073741823) + 1))) > pick::<bool>((w65 != 756216307), (4637i16 == 32_767), pick(false, false, true))), pick(((-270068726i32 >> (-128i8 & 31)) != i32::make(73180)), ('b81: { if (!true) { break 'b81 false; } (!true) }), ('b82: { if (!false) { break 'b82 true; } false })), (-69221542i32 < i32::make(62524))) }, pick::<S0>(false, pick::<S0>((!(C0 != C0)), S0 { f0: (((match v2 { 14 => 0.3f64, p83 @ 20..=97 => 33.212f64, 42..=89 => 1.70e-85f64, 0..61 if (C0[w65 % 6] <= C0[4]) => -57.911f64, _ => -75.770f64 }) % (40.471 % 0.5)) + 620524.0), f1: ((37i32 & ((if false { -1_846_938_756i32 } else { 66i32 }) ^ 69i32)) < 57i32) }, (match w4 { p85 if false => S0 { f0: (33.897 + 432880.96), f1: false }, _ if true => S0 { f0: -35.161, f1: false }, 0b10010i64 => S0 { f0: 352435.0, f1: (176531.9f64 > pick((!(C0 == C0)), (pick(true, 189543.1f64, 116555.6166f64) + (w65 as f64)), pick((C0 != C0), 100.0f64, 8.10e80f64))) }, 0i64 => S0 { f0: 2.632, f1: ((C0 == C0) != (match p76 { -2536217753715041467i64..-2536217753715041446i64 => true, _ => false })) }, -3..=0b11010011111000010101100111100111111000000000110111010001110110 => S0 { f0: 50.928, f1: true }, w86 => S0 { f0: pick((68i32 == i32::make(61050)), pick::<f64>((v1 != v1), pick((61isize > 48), pick(false, 76.355f64, 8.83e-192f64), 3.90f64), 322981.6884f64), (((95.696f32 + 2.0f32) as f64) + -606728.6332f64)), f1: (v1[(w4 as usize) % 439] < ((u32::make(1989) ^ v1[v2 % 439]) & v1[66])) } })), S0 { f0: (('b87: { if (v1 != (match w4 { 17179869151..17179869185i64 if (68u32 > ('b88: { if (11i8 < (((if false { 91i8 } else { 41i8 }) & 7) * (pick(false, 53i8, 0x30i8) & 7))) { break 'b88 v1[(v3 as usize) % 439]; } { let b89: u32 = ((v1[(v3 as usize) % 439] / (v1[w65 % 439] | 1)) ^ v1[150]); (b89 ^ add_u32(v1[124], 55u32)) } })) => v1, _ => v1 })) { break 'b87 v1[250]; } { let b91: u32 = v1[(v3 as usize) % 439]; (b91 ^ v1[w65 % 439]) } }) as f64), f1: matches!(v3, -9223372036854775808..32) })), S1(S0 { f0: -26.695, f1: ((43895u16 != 57u16) | ({ let b92: i32 = -1883180752i32; (b92 ^ (-2147483647i32 & 35i32)) } != (-16 & i32::make(22121)))) }, pick::<S0>(((-84.709f32 + (3.99e-22f32 * -35.360f32)) <= ((21.660f32 + -68.275f32) - 3.72e12f32)), S0 { f0: 78.717, f1: ((pick::<u8>(true, 0x20u8, 5u8) == 115) & (pick((32u64 < 70u64), 0x45i32, i32::make(78290)) > 1)) }, S0 { f0: (match w65 { 29 => 68.89f64, 871184858usize => 933332.2f64, 4053887779 => -1.0f64, 0usize..8 => -892877.0f64, 8 | 84 | 435929216 | 1205833070 => (C0[(p76 as usize) % 6] as f64), _ => (-60.138f64 + 2.6e-135f64) }), f1: ('\u{7f}' > '0') }))] });
                        }
                    }
                    let v94: i64 = (w4 ^ i64::make(42977) ^ (-(-19 >> 1)) ^ v3 ^ (v3 & (&v3).val()) ^ (!v3) ^ (if matches!(v3, _ if ((((if (!(v2 == v2)) { ((v1[137] & 32767) * ((110i8 as u32) & 32_767)) } else { v1[168] }) & 32767) * (u32::make(51066) & 32767)) <= ('b95: { if matches!(v3, i64::MIN..3) { break 'b95 (match v2 { 16777205..16777217 if ((-39.408f32 / (match w4 { -6805963127320767881 | -6040414455603359170i64 | 1125899906842625 | 8_056_035_565_292_055_182 => (if true { 9.18e-6f32 } else { 709863.235746f32 }), -9006651104776277892 => 89.466f32, _ => (-19.673f32 * 24.945f32) })) >= -203969.958846) => 87u32, 2147483648..=4294967295 => v1[(v3 as usize) % 439], 1679098329 => u32::MAX, _ => v1[v2 % 439] }); } ((v1[145] | 2_147_483_648) - (u32::make(99114) & 2147483647)) }))) { (((134217727i64 & 2147483647) * (v3 & 2_147_483_647)) & (!-9_171_626_919_032_657_817i64)) } else { ((v3 ^ pick(true, w4, (v3 & w4))) | w4) }) ^ (((-((if (!false) { -1003753265i32 } else { 2128994331i32 }) >> 1)) ^ (1451459640i32 << (pick::<usize>(('A' == 'Q'), 18usize, v2) & 31))) as i64) ^ 8608882915634285817);
                }
                8 => {}
                0x9 => {
                    let mut v97: isize = (((-1_602_945_424 & 1073741823) + (93 & 1073741823)) & ({ let b98: isize = pick(((7u8 < (match v2 { p99 @ 94usize..=0b11111111111111111111111111111110 if (first(&C0[..], 38_982u16) == C0[(w4 as usize) % 6]) => 92u8, _ => 42u8 })) & ((v2 | 0b10100110110101000000110101111usize) <= v2)), isize::make(56129), (((if false { -14isize } else { -1992153583isize }) & 1073741823) + (-1_060_353_981isize & 1073741823))); (b98 ^ ((0isize & 1073741823) - (isize::make(26937) & 1_073_741_823isize))) } << (((u8::make(70375) & 7) * (17u8 & 0b111)) & 31)));
                    let mut v101: f64 = ((match v2 { p102 @ 82..=0b111111111111111111111 => ((u8::make(69525) as f64) + (((C0[0] & 32767) + (pick(false, C0[v2 % 6], C0[(w4 as usize) % 6]) & 32767)) as f64)), 509303299..509303325 => 47.47f64, 38..69 => (-('b105: { if ((false & true) && (32u8 >= 7u8)) { break 'b105 (47.686f64 * -38.900f64); } (-(match v97 { 49isize..=795292986 if (v1 == pick::<[u32; 439]>((v1 != v1), v1, v1)) => 7.319f64, -1569949894 => 56.109f64, w106 => 44.979f64 })) })), p103 @ 15..=131_071 => (if ((v1 != v1) || (v1[113] < (v1[p103 % 439] % (v1[v2 % 439] | 1)))) { (match p103 { p107 @ 29..=1484179874 if (v3 != (false as i64)) => 7.21e-115f64, 15usize => -8.86f64, p108 @ 0b1011..=2886220364 => (505091.0165f64 * 3.58e147f64), _ => 718756.998834f64 }) } else { ((-47.701f64 - -516528.05312f64) * 10973.7602f64) }), 67..87usize => 33.800f64, w104 => -688943.643f64 }) - pick::<f64>((((v97 & 1073741823) + (((v97 & 32767) * (v97 & 32767)) & 1073741823)) == v97), 43.750f64, (((17u64 | (0x2au64 & ((0b111011010101000000010100101010110110000101111101100011001000111u64 & 2147483647) * (9_305_911_273_807_971_715u64 & 2147483647)))) as f64) + ((match w4 { 0x1..=6313388370048391877 if ((C0[(v3 as usize) % 6] << ((add_u32(v1[(v97 as usize) % 439], sub_u32(v1[(v97 as usize) % 439], 1u32)) >> ((match w4 { -463_482_743_475_774_878..-463_482_743_475_774_865 => 1849916990i32, 67 => 32i32, 64..=68 => 890_006_401i32, 43 if (C0 == C0) => -1i32, _ => 98i32 }) & 31)) & 15)) > C0[2]) => 0.0f64, 78i64..98 => (1.3e-63f64 * 1.0f64), -7606407423979846946i64..=0x1b02226931116358 if (pick::<f32>((v1 != v1), (((u8::make(38959) | 128u8) - (0x40u8 & 127)) as f32), pick::<f32>(((v1 == v1) & (69i16 < -8)), pick::<f32>((65i8 != 64), pick::<f32>(true, 285397.1f32, -865704.0f32), 50.88f32), 57.227f32)) < 100.0) => pick(false, -64.864f64, 7.1e-192f64), -2_373_329_975_524_135_323i64 | -545676383787563218 | 2337186896798463642 => pick::<f64>(false, 4294967296.0f64, 18.378f64), -4222825495167808557i64 | 15 | 19 | 2954715173814512061 => -21.772f64, w111 => (794133.11f64 % -52.303f64) }) % (pick((!true), -62.749f64, -605126.94588f64) * 52.519f64)))));
                }
                10 => {
                    let mut v112: Option<[u16; 4]> = Some([((((38u8 & 127) + (1u8 & 127)) as u16) | ((0x52u16 & 0x7f) * ((C0[2] ^ (match v2 { p113 @ 80..=1_217_524_817 => C0[(v3 as usize) % 6], _ => C0[(v3 as usize) % 6] })) & 127))); 4]);
                    let mut v115: i16 = 2215;
                }
                _ => {
                    let v116: f64 = pick(((!((C0[5] >> (0x2001i16 & 15)) == ((u16::make(86293) | 32768) - (C0[(v3 as usize) % 6] & 32767)))) != (pick((((pick::<u64>(true, 59u64, 85u64) & 9223372036854775807) + (15574110268363462816u64 & 0x7fffffffffffffff)) <= { let b117: u64 = pick::<u64>(true, 1073741825u64, 37u64); (b117 ^ 0xb62725bfc050bb8bu64) }), ((1025i32 | 11i32) >= 16), (90i8 <= 1)) < true)), (if ((16_147_229_069_895_206_960u64 <= (41.343f64 as u64)) ^ (65536isize == -3isize)) { 19.898f64 } else { (74.603f64 + (pick::<f64>((match w4 { -5_441_119_130_671_817_595..-5441119130671817584 => true, _ => false }), (0.0f64 - (-738179.0806f64 / -56.876f64)), ((-24.149f64 * 73.492f64) * (C0[v2 % 6] as f64))) + -688345.04215f64)) }), ('b118: { if (53u64 <= (u64::make(64003) ^ 0x868a6f694a9500ca)) { break 'b118 pick(((pick((C0 != C0), v1[(w4 as usize) % 439], v1[(v3 as usize) % 439]) ^ v1[v2 % 439]) > v1[(w4 as usize) % 439]), pick(((v2 < v2) & (true || matches!(v3, -1160216249705330755 | -2 if (v1[v2 % 439] >= ('b119: { if ((22u32 << ((!976_625_824i32) & 31)) <= u32::make(33761)) { break 'b119 ((add_u32(4_294_967_294u32, 2_223_865_025u32) & 32_767) * (u32::make(80446) & 32767)); } first(&v1[..], v1[(w4 as usize) % 439]) }))))), 60.402f64, (if (55i32 <= i32::make(34562)) { (14u8 as f64) } else { 4.44e-88f64 })), (56.149f64 * -638583.7f64)); } ((usize::make(46013) >> (('b120: { if (!(true || true)) { break 'b120 ((C0[(v3 as usize) % 6] % (0x5e15u16 | 1)) ^ 38_776u16); } sub_u16(C0[(w4 as usize) % 6], (if true { C0[(w4 as usize) % 6] } else { C0[v2 % 6] })) }) & 31)) as f64) }));
                    match &C0 {
                        [p121, p122, p123, .., p124, _] => {
                            if (('b130: { if ((100u64 as u32) == u32::MAX) { break 'b130 ('b131: { if (!(match v2 { 23..=2431084772 => true, _ => false })) { break 'b131 i8::make(17169); } ('b132: { if (matches!(v2, 0x0..93) == (pick(false, w4, w4) < v3)) { break 'b132 ((v3 ^ (!v3)) as i8); } ((-10i8 & 63i8) - (44i8 & 63)) }) }); } ((i8::MIN & 7) * ((((77i8 ^ ({ let b133: i8 = 33i8; (b133 ^ 17i8) } >> (25u16 & 7))) & 63i8) - (55i8 & 63)) & 7)) }) == 46i8) {
                                let v134: i32 = ((((('b135: { if (!(match w4 { -9223372036854775808 => true, _ => false })) { break 'b135 ('b136: { if (!true) { break 'b136 -1259465553isize; } 4isize }); } 33isize }) & 32_767) * (((sub_isize(-1872146417isize, 74isize) & 1073741823) + ((96isize % ((66isize & 1073741823) + 1)) & 1073741823)) & 32767)) ^ (0b10000000100101110010000010000isize & -2isize) ^ (match w4 { 7 => 1isize, -8950024965838920264 | 1_844_129_936_383_283_983i64 | 4761254331630754557 | 6487471236967232964 if (4_231_981_936_672_979_291u64 > 11_415_107_434_373_334_401) => 1_577_657_462isize, 0x27 => (pick::<isize>(false, 51isize, 548474589isize) & 0b101010101001010100101011000111isize), 4727473410744822563 if (C0 != [div_u16(((*p124 & 32767) + ((first(&C0[..], *p122) % (*p121 | 1)) & 32767)), ((*p123 & 32767) + (u16::make(32575) & 32767))); 6]) => pick((match w4 { 14 => true, _ => false }), -2147483648isize, ((8isize & 1073741823isize) + (-1_777_739_967isize & 1_073_741_823))), _ if (0x2usize != usize::make(53575)) => 91isize, w137 => 0b1111111111111111111111111111110isize }) ^ 43isize ^ (0x7fffisize | 4194304isize) ^ 67isize ^ (-743_920_336isize & ((-631_672_675isize ^ 41isize) ^ 1295377427isize)) ^ (('b138: { if (match w4 { 3822792516986864895..3822792516986864927i64 => true, _ => false }) { break 'b138 21isize; } 0isize }) << (u8::make(28844) & 31)) ^ ('z' as isize) ^ isize::make(65502) ^ 0x31isize) as i32);
                                print!("f3 {:13}\n", 659280.461f64);
                                let v139: usize = sub_usize(v1.len(), ((0xffffffffusize / (v2 | 1)) / (v2 | 1)));
                            } else {
                                let v1: usize = ((((((v2 & 2147483647) + (2 & 2147483647)) & 2147483647) + (v2 & 2147483647)) & 2147483647) + ((v2 & add_usize(('b141: { if true { break 'b141 ((v2 | 2_147_483_648) - (((722023776usize & 2147483647) + (usize::make(38562) & 2147483647)) & 2147483647)); } v2 }), ((v2 & 32767) * (sub_usize((((v2 ^ v2) & 2147483647usize) + ((v2 % (v2 | 1)) & 2147483647usize)), v2) & 32767)))) & 2147483647));
                                let mut v142: u8 = ((0b11001000 & 0x7) * ((add_u8(2u8, (166u8 / (85u8 | 1))) ^ 18u8) & 7u8));
                                let v142: &'static str = "tab\there";
                            }
                        }
                        [..] => {
                        }
                        [_, 3..=25643u16, 16u16 | 60 | 25963, p125, p126, p127] => {
                        }
                        [_, _, 22822..22865u16, p128, p129, _] => {
                        }
                        _ => {
                        }
                    }
                }
            }
        }
    }
    E1::V2((((-2_089_265_005 & 1073741823i32) - (-1_700_116_218 & 1073741823)) ^ 2147483647))
}

fn f5(mut a0: E1) -> S2 {
    let v1: u16 = (((((33u16 & 127) * (C0[2] & 127)) % (first(&C0[..], u16::make(89363)) | 1)) | 32768) - ((((((C0[1] | 32768) - (C0[2] & 32767)) ^ C0[1]) | 0x8000) - ({ let b2: u16 = ('b3: { if (4_261_027_313u32 < (if true { (4117608513u32 & 22u32) } else { (2360949814u32 | 0b11010000111110100100100001100100u32) })) { break 'b3 16u16; } C0[2] }); (b2 ^ C0[2]) } & 32767u16)) & 32767));
    match 73i32 {
        2..=52 => {}
        71 | 524_287 | 524289 if ((C0 != pick((!('"' == '\\')), pick((u32::MAX <= 35u32), pick(true, C0, C0), C0), [((sub_u16(0b1001100111011000u16, (C0[(v1 as usize) % 6] << (0b110001110100100010100000101110110100100111101110110100011101110u64 & 15))) | pick((0b1000001u32 == 27), C0[(v1 as usize) % 6], v1)) << (C0[(v1 as usize) % 6] & 15)); 6])) || (v1 != u16::make(14101))) => {}
        p4 @ 88..=900_495_616 if (!(96u64 < 0x6363e36db3386bd4u64)) => {
            let v6: u64 = ((1 | 9223372036854775808) - (('b7: { if ((if (!(-15.101f64 != -20.74)) { (((-({ let b8: i64 = 7_318_544_043_150_983_264i64; (b8 ^ 38i64) } >> 1)) & 4611686018427387903) - (-1i64 & 4611686018427387903)) } else { 7428957843064199747i64 }) > -15) { break 'b7 18_023_380_177_538_925_161u64; } pick::<u64>(matches!(v1, 0..82u16), ((3_815_427_462_668_568_250u64 | 9223372036854775808) - (73u64 & 9223372036854775807)), 26u64) }) & 9_223_372_036_854_775_807));
            match a0 {
                E1::V0(..) => {}
                E1::V2(..) => {
                    let v13: i32 = i32::make(64332);
                    if (-650478.380196f32 > 1.0) {
                        return S2(9.41e13f32);
                    }
                }
                E1::V4 => {}
                E1::V3 => {}
                E1::V1 { x0: p10, x1: p11 } => {}
            }
        }
        w5 => {
            let t14: Option<(bool,)> = Some(((0x4ei8 != 0b101000),));
            print!("f5 | {:08} | {:?}\n", w5, t14);
        }
    }
    let mut k15: u32 = 0;
    let v16: i64 = loop {
        k15 += 1;
        if k15 > 5 {
            break (match v1 { p17 @ 18..=20 => 57i64, 0u16..41u16 if (-12_522i16 <= 1023) => ((-9_180_973_245_503_185_482i64 & 0b11111111111111111111111111111111111111111111111111111111111111i64) + (v1.val() & 4611686018427387903i64)), 71 if (-6316153543330180935i64 > (true as i64)) => (((6_607_100_909_457_289_127i64 & 4_611_686_018_427_387_903) - (((4622356813178200120i64 | 0x16i64) ^ -8i64) & 4611686018427387903)) | add_i64((if (false & true) { ((2097153i64 & 4611686018427387903) - (-1i64 & 4611686018427387903)) } else { 30i64 }), ((-3826801119735668337i64 & -8299691509793983204i64) | { let b19: i64 = -7413836408474969719i64; (b19 ^ 13i64) }))), _ => (-(1200089796209677338i64 >> 1)) });
        }
        if ((pick((16777215i32 <= 1), ((52usize % (((0x4busize | 2147483648) - (131072usize & 2147483647)) | 1)) % (0x4busize | 1)), 78usize) / ((3197819136usize ^ add_usize(usize::make(44356), (((0x3cf37be0usize | 2147483648) - (3681384419usize & 2147483647)) & (((111_059_276usize / (24957441usize | 1)) & 2147483647) + (2032509452usize & 2147483647))))) | 1)) != (((usize::make(27649) ^ 55usize) & 2147483647) + (((255 / (1_973_910_117 | 1)) | (((3_840_721_794 & 2_147_483_647) + (((0b10110010010101001111111001011100usize & 2147483647) + (2usize & 2147483647)) & 2147483647)) % (131071 | 1))) & 2_147_483_647))) {
            let mut o20: Option<u32> = Some(0);
            'l22: while let Some(n21) = o20 {
                o20 = if n21 == 0 { None } else { Some(n21 - 1) };
                for i23 in 0xbi64..11 {
                    match &C0[..] {
                        [] => {
                        }
                        [p24, _] => {
                            let v26: u64 = (((2305646818213934131 ^ (match i23 { 0x2e..=67 => (0x1u64 & 0b1011010110000011100010001000000100011011000100000001011110011010u64), _ => ((pick::<u64>(true, 93u64, 69u64) & 9223372036854775807) + (1430613205026624687u64 & 9223372036854775807)) }) ^ 59 ^ 15_402_794_472_337_634_769 ^ 18446744073709551615 ^ 52 ^ u64::make(76530)) | 9223372036854775808) - ((((if (match n21 { 0..2 => true, _ => false }) { (((1u64 & 9_223_372_036_854_775_807) + (56u64 & 9_223_372_036_854_775_807)) ^ 3992017188596610075u64) } else { 0x8e14f6fee40ec039u64 }) ^ 58) & (0x41 / (u64::make(5846) | 1))) & 9223372036854775807u64));
                            let v1: i64 = i23;
                        }
                        [r25 @ ..] => {
                        }
                        _ => {
                        }
                    }
                    match C0 {
                        [p29, p30, _, .., p31] => {
                            let v38: Option<K0> = (match i23 { p39 @ 99..=4_398_046_511_104 => Some(K0::V1), p40 @ 98..=7_693_086_564_127_094_033 => Some((match p30 { p42 @ 91u16..=8193 => K0::V1, 68 if (match p30 { 12427u16..=53194u16 => true, _ => false }) => K0::V0, _ => K0::V0 })), _ => None });
                        }
                        [.., p32] => {
                        }
                        [11, .., p33, p34, p35] => {
                            let v44: i8 = (match v1 { 51..98 => ((15i8 & 0b111111) + (-86i8 & 63)), 15295 | 0b1000000000000000 | 43_771 if matches!(v1, 22_191u16 if ((!(!(!(55213u16 < v1)))) || ((((3929164053usize >= 100) || (match v1 { 0..=1685 => true, _ => false })) == (i23 < i23)) && true))) => ((-(-102i8 >> 1)) << (isize::make(75979) & 7)), 0b110101..=59352u16 => (!-100i8), w45 => i8::make(11227) });
                            let v46 = (match p35 { p47 => f3() });
                        }
                        [_, _, p36, p37, _, _] => {
                            let v48: [u32; 201] = [k15; 201];
                        }
                        _ => {
                            let v49: u64 = (u64::make(60023) ^ ((((&i23).val() + i23) / i23) as u64) ^ (62i16 as u64) ^ ('b50: { if ((((pick::<i16>(true, 31983i16, 2i16) & 16383) + (-13704i16 & 16383i16)) | (((18820i16 / ((0x10i16 & 16_383) + 1)) & 16383) - (i16::make(515) & 16383))) < 3) { break 'b50 pick::<u64>((a0 != a0), { let b51: u64 = 4_819_159_303_853_853_013u64; (b51 ^ ((pick(true, 7637969037760785816u64, 22u64) & 2147483647) * (34359738367u64 & 2147483647))) }, 69u64); } (32u64 << (78i8 & 63)) }) ^ 0b11100000011101101001010111100110101110100101110111001010010110 ^ 49 ^ (if (C0 == [26796u16; 6]) { (81u64 >> ((sub_u16(v1, (C0[(n21 as usize) % 6] | C0[(v1 as usize) % 6])) | ((v1 & 32767) + (((C0[(i23 as usize) % 6] | 32768) - (v1 & 32767)) & 32767))) & 63)) } else { 281474976710657u64 }) ^ 12107906843241379628 ^ ((67 & 9223372036854775807) + ((if ((((7278813270259047375u64 | 9223372036854775808) - (17_307_240_022_214_807_756u64 & 9223372036854775807)) >> (((0x4cu8 & 7) * (99u8 & 7)) & 63)) != ('b52: { if (-213559.0f64 >= 0.1) { break 'b52 ((57u64 & 0b111111111111111111111111111111111111111111111111111111111111111) + (981_169_212_637_421_298u64 & 9_223_372_036_854_775_807)); } (72u64 >> (k15 & 63)) })) { (14228378832118424118u64 | u64::make(50982)) } else { (50u64 >> (49u8 & 63)) }) & 9223372036854775807)));
                            if (pick::<u32>(('\n' <= '_'), (n21 ^ n21), ({ let b53: u32 = 76u32; (b53 ^ n21) } & (k15 | (u32::make(61439) ^ ((100.0f32 as u32) ^ k15))))) <= (if (((86u8 as usize) <= usize::make(52093)) & matches!(i23, i64::MIN..8i64 if ((0x21f4d547u32 <= (false as u32)) == (!(match v49 { 8589934592 => true, _ => false }))))) { 3070034992u32 } else { n21 })) {
                                let mut v54: i32 = -19;
                                let v55: Option<K0> = Some(K0::V0);
                            }
                        }
                    }
                    if ((a0 != pick(((-((if (!false) { (79i32 / ((758106643i32 & 0x3fffffff) + 1)) } else { -19i32 }) >> 1)) < i32::make(44056)), E1::V0(-57.54f32, 52), f3())) ^ ((2u64 ^ 60u64) >= (13169826010102502426u64 ^ 0x45))) {
                        match a0 {
                            _ if ((i23 & 18i64) < i23) => {
                                let mut v58: S3 = S3 { f0: Pair { a: false, b: false }, f1: [(!matches!(i23, 58i64..=89)); 3] };
                            }
                            E1::V2(..) => {
                                print!("f5 | {:*<1}\n", n21);
                            }
                            w57 => {}
                        }
                    } else {
                        let v59: i32 = (match a0 { E1::V3 => ((-328759851i32 & 32767) * (((74i32 & 1073741823) + (8192i32 & 0x3fffffffi32)) & 32767)), E1::V4 => ((('b64: { if (((i23 <= i23) & (14i32 >= 45i32)) >= false) { break 'b64 { let b65: i32 = -13i32; (b65 ^ 131073i32) }; } (match n21 { 0..2 => 251921086i32, w66 => ((16_777_215i32 & 0x3fffffff) - (15i32 & 1073741823i32)) }) }) & 1073741823) + ((pick((!(48u8 != 20)), true, (match i23 { -5034602245796301737..=-2356854541463371399i64 => true, _ => false })) as i32) & 1073741823)), E1::V2(..) => 1682333106i32, E1::V1 { x0: p61, x1: p62 } => -1586225367i32, E1::V0(_, p60) => p60 });
                    }
                }
                if (0x10000i32 >= { let b67: i32 = pick::<i32>((((pick::<char>(true, ' ', '\n') as i8) > (({ let b68: i8 = 65i8; (b68 ^ 93i8) } & 63) + (-1 & 63))) ^ ((match n21 { 2097153 => 88287.0f64, 32 | 33 | 2700313222 if ((0u8 as f64) == pick((((n21 >= n21) ^ true) | ((-1317899173121933471i64 > -9_223_372_036_854_775_807) == (35i64 >= 1152921504606846975i64))), pick::<f64>(((46u8 != 26) == (false | true)), 1.62e-56f64, -615619.0f64), (pick((C0[0] < C0[1]), 1.0f64, (0.0f64 * 546381.4414f64)) - (-4751362977912581598i64 as f64)))) => 5.26e-165f64, 3 => -53.850f64, p69 @ 69..=791_382_947u32 if true => 2.5f64, w70 => -17.898f64 }) != (match v1 { 0b1110011101110101 => -966961.93067f64, _ => 100.0f64 }))), (-((pick::<f64>((match n21 { 0x20 | 3621370599 => true, _ => false }), -967316.591702f64, (8.69e197f64 * -37.7f64)) as i32) >> 1)), (((-1i32 ^ (!((3i32 & 0x7fff) * (-951838193i32 & 32767)))) & 1073741823) + (1i32 & 1_073_741_823))); (b67 ^ ('b72: { if ((((i32::make(31294) & 1_073_741_823) - ({ let b73: i32 = -2147483647i32; (b73 ^ 1452569670i32) } & 1073741823)) > (0x61 ^ 1500253199)) || (C0 == C0)) { break 'b72 83i32; } 4341569i32 })) }) {
                    assert!((!matches!(k15, 31)));
                    let v74: i64 = ((if (-1385223502i32 <= 71) { 0b101101i64 } else { ((-(i64::make(94688) >> 1)) << (((sub_i64(2315881388099664579i64, 94i64) & 2147483647) * ((&v1).val() & 2147483647)) & 63)) }) ^ ('b75: { if (14i32 != ((4 & 1073741823) + (0 & 1073741823i32))) { break 'b75 n21.val(); } -6i64 }) ^ (10 & 61) ^ -9 ^ 2058847916583519433 ^ total(&C0[..]) ^ 45 ^ 56 ^ 3338507383769725833 ^ 22);
                }
                println!("f5, {}, {}, {:?}, {:#?}", k15, 165u8, C0, C0);
            }
        } else {
            let mut v76: i8 = { let b77: i8 = (((31i8 | (((i8::make(54253) & ((15u8 as f64) as i8)) & 63) - (106i8 & 63))) & 63) + (add_i8((match a0 { E1::V3 => ('b82: { if (false | true) { break 'b82 ((-92i8 & 7) * (-1i8 & 0x7)); } 27i8 }), E1::V1 { x0: _, x1: p80 } => 0x21i8, E1::V4 => ((!i8::MIN) << (0x4dd28ed80d66c920u64 & 7)), E1::V2(p81) => 12i8, E1::V0(..) => 63i8 }), (if false { -19i8 } else { -8i8 })) & 63)); (b77 ^ (pick(((-87_031_349i32 == -9) | ((1i8 != 80) == (v1 < C0[(v1 as usize) % 6]))), ('b83: { if (a0 != a0) { break 'b83 0x15i8; } i8::make(1273) }), 15i8) ^ ((0x5ai8 & 63) - (((-13i8 & 7) * ((((0x8257d79d9aa6a79du64 as i8) & 63) + (0x1bi8 & 63)) & 7)) & 63)) ^ 0x3i8 ^ (match k15 { 1878921864 => pick::<i8>((k15 <= k15), 65i8, 120i8), 53 if (((1_579_662_373u32 & 32_767) * (0x7b3897a7u32 & 32_767)) == (true as u32)) => ((i8::make(58763) & 7) * ((9i8 / ((16i8 & 63) + 1)) & 7i8)), p84 @ 2919962338..=3855606191 => 0b1010110i8, p85 @ 772525661..=3_281_751_145 if (pick((((-94.462f32 % 880167.05f32) as i16) <= -32767), 404714127i32, (1883095849i32 / (((-1_588_297_986i32 & -16i32) & 1073741823) + 1))) < (-(((0b1010011 & 32767) * (-177493961i32 & 32767)) >> 1))) => ((9i8 & 63i8) - (0x4di8 & 63)), p86 @ 18..=2_043_489_683 if ((('b87: { if (match p86 { 0x7 | 262_143 => true, _ => false }) { break 'b87 ((256i64 & 4611686018427387903) + ((84i64 | 2147483648i64) & 4611686018427387903)); } ('\u{e9}' as i64) }) ^ total(&C0[..])) < 4_592_557_126_333_347_205) => ((pick(false, 7i8, 7i8) & 7) * (7i8 & 7)), w88 => (-32i8 ^ 45i8) }) ^ 12i8 ^ -30i8)) };
            let v89: usize = ((((0x11usize & 32767) * (67108863 & 32767usize)) & 32767usize) * ((((((0x0 | ('b90: { if (13_736_711_047_229_187_409u64 != 75u64) { break 'b90 ((C0.len() & 32767) * (27usize & 32767)); } 90usize })) & 32_767) * ((86 >> (((-9i32 & 1073741823) - ((pick::<i32>(false, -10i32, 77i32) >> (v1 & 31)) & 1073741823)) & 31)) & 32767)) | 2147483648) - (31usize & 2147483647)) & 0x7fff));
        }
        match C0 {
            [p91, p92, p93, ..] => {
            }
            _ => {
            }
        }
    };
    let mut v94: i16 = ((i16::make(21640) & 16383) - (((((((-11_460 ^ 0b101101011110111) & 16_383) + (16570i16 & 16383)) >> (k15 & 15)) | 69) ^ (false as i16) ^ (!(match a0 { E1::V4 => i16::make(21382), E1::V0(p95, _) => 22i16, E1::V3 => ((-32768i16 & 0b11111111111111) + (81i16 & 16383)), E1::V1 { x0: p96, x1: p97 } => (38i16 % ((-12i16 & 16383) + 1)), E1::V2(_) => pick(false, -9i16, 78i16) })) ^ 15 ^ (((((22329 & 127) * ((if false { 27_602i16 } else { 86i16 }) & 127)) & 127) * (6518 & 127)) >> (u32::make(36593) & 15)) ^ -30_325 ^ (if (true > pick((109u8 < 95u8), false, (false ^ true))) { 1i16 } else { (((-77i8 as i16) & 16383) - (('z' as i16) & 16_383)) }) ^ i16::MAX ^ ((-14 & ((13246 & 127) * ((3818i16 % ((22869 & 16383) + 1)) & 127i16))) << ((91i8 << (4_793_147_441_471_157_434u64 & 7)) & 15))) & 16383i16));
    println!("f5{}{:#06x}{:e}", v94, v94, 47u8);
    print!("f5 | {:011} | {} | {}\n", v1, k15, v94);
    a0 = E1::V2(20);
    let v98: i32 = 44;
    for i99 in 0..C0.len() {
        let mut v100: u8 = (match v1 { 33u16..=92 => (((pick::<u8>(((!false) && (i99 <= i99)), 71u8, 4u8) & 127) + ((u8::make(59446) | 5u8) & 127)) >> (((((50u32 & 2147483647) + (k15 & 2147483647)) | pick::<u32>((C0[(v1 as usize) % 6] <= 93), pick::<u32>(true, k15, k15), (match i99 { p102 @ 65..=33_554_433 if (v98 <= (v94 as i32)) => k15, 3_600_139_440 if ({ let b103: i64 = ((((v16 & 2147483647i64) * (v16 & 2147483647)) & 2147483647) * (((((v16 & 4611686018427387903) + (v16 & 4611686018427387903)) & 4611686018427387903) - ((43i64 % ((v16 & 0x3fffffffffffffff) + 1)) & 4611686018427387903i64)) & 0x7fffffff)); (b103 ^ v16) } != (((((pick::<i64>(true, v16, v16) & 0b11111111111111111111111111111111111111111111111111111111111111) + (v16 & 4611686018427387903)) & 4611686018427387903) + ((!v16) & 4611686018427387903)) % ((((v16 & 4611686018427387903) - (((v16 & 4611686018427387903) + (v16 & 4611686018427387903)) & 4611686018427387903)) & 4611686018427387903) + 1))) => k15, 3878036927 => 25u32, 0usize | 2544835582 | 3_020_093_609 => 0xfffffffu32, 0..1_055_258_812 => k15, _ => k15 }))) | (v16 as u32)) & 7)), 22_333 | 61837 => 0u8, 0..256 => 1u8, 11_413..=32767 => ((70u8 << ((((((3324680073431044563u64 & 9223372036854775807) + (78u64 & 9223372036854775807u64)) & 2147483647) * (67u64 & 2147483647)) / ((13445152936910681623u64 % (div_u64(4u64, 697554084429023341u64) | 1)) | 1)) & 7)) >> ((((pick((false ^ true), i99, 28usize) as u32) | 2_147_483_648) - (k15 & 2147483647u32)) & 7)), p101 => ('b105: { if (pick((126i8 != (67 ^ 22i8)), ('b106: { if (true || true) { break 'b106 k15; } k15 }), (k15 ^ k15)) <= (k15 / (k15 | 1))) { break 'b105 46u8; } (if matches!(p101, 0u16..2 if (((('b107: { if (C0 == [u16::make(18519), C0[5], (((32768u16 | u16::make(48674)) & 127) * (69u16 & 127)), (false as u16), ((p101 & 127u16) * (38252u16 & 127)), 57_608u16]) { break 'b107 v94; } (!v94) }) & 60i16) <= pick::<i16>(matches!(v16, 85i64), (v94 | (v94 | -14218i16)), pick((C0 == [v1, pick(((9isize << (C0[2] & 31)) == isize::make(59261)), (pick((!false), first(&C0[..], v1), (v1 ^ 30u16)) ^ v1), first(&C0[..], ((C0[(v1 as usize) % 6] & 32767) + (v1 & 32767)))), p101, ((v1 / (84u16 | 1)) / (0b1110010010110101u16 | 1)), C0[2], (((((C0[(v94 as usize) % 6] & 127) * (first(&C0[..], v1) & 127)) | p101) & 32767) + (((((208488.53f64 as u16) << (C0[1] & 15)) & 32767) + ({ let b108: u16 = C0[5]; (b108 ^ (if false { p101 } else { v1 })) } & 32767u16)) & 32_767))]), 14976i16, v94))) | ((6.3e5f32 * pick((v16 > v16), (9.40e-24f32 / 70.67f32), 462657.049119f32)) == 2.92e2))) { 0u8 } else { ('b109: { if (v94 > { let b110: i16 = 0x1fi16; (b110 ^ -17985i16) }) { break 'b109 57u8; } (60u8 << (9048591094889361149u64 & 7)) }) }) }) });
        if ((-(v94 >> 1)) == i16::make(21964)) {
            return pick::<S2>((0x869878d251298787u64 > 2644695213564748718), S2((pick::<f32>((!(!true)), -43563.873f32, pick(false, 8.29e-5f32, (match i99 { 0x61 if matches!(v94, 15_194i16) => -79198.0f32, 2848631401 => -362233.98f32, _ => 2.30e25f32 }))) % ((5.40e-17f32 % (-5.561 + 14.171)) * 479228.4f32))), S2(pick(true, ('b112: { if (-3.409f64 < -59.203) { break 'b112 (4294967296.0f32 / (4.78e1f32 + -87.486f32)); } 648108.3f32 }), (-26.818f32))));
        }
    }
    let mut v113: i32 = v98;
    let mut v16: u64 = 82;
    let mut v115: i32 = (v98 ^ ((v113 & 1073741823) - (v113 & 1073741823)) ^ v98 ^ v98 ^ v98 ^ ((1861417479 & 32767) * ((((!(!sub_i32(v113, v113))) & 32767) * (v113 & 32_767)) & 32767)) ^ i32::make(70722));
    (if (((if (pick((false == true), i32::make(59269), v113) <= v113) { i8::make(42073) } else { add_i8((((-1i8 & 7) * (1i8 & 7)) >> (i16::make(51742) & 7)), -28i8) }) >= (25 >> (pick(((-44.516f32) < -62.538), ((((52usize & 32_767) * (583_040_212usize & 32767)) & 2147483647) + (pick(false, 3_323_247_784usize, 0x60usize) & 2147483647)), ((4_139_058_631usize & 32_767) * ((if false { 2_904_105_286usize } else { 56usize }) & 32767))) & 7))) == (!true)) { pick(((81i32 & ((((v98 & 32767) * (((v98 & 1073741823) + (593088017i32 & 1073741823)) & 32767)) & 1073741823) + (2147483646i32 & 1073741823))) < v113), (match k15 { 2451625051 if (pick::<i16>((((8171404113463011248u64 != 4109072053588999973) ^ (54isize == -1916022612)) == (i16::make(21293) < ((v94 & 127) * (-20566i16 & 127)))), (((v94 & 16383) - (v94 & 16_383i16)) ^ { let b116: i16 = v94; (b116 ^ (69i16 | v94)) }), ((if (C0 == [(-6777673803195853800i64 as u16); 6]) { v94 } else { v94 }) | div_i16((20_480i16 ^ v94), 97i16))) == v94) => pick::<S2>((match v98 { 2047 => true, _ => false }), S2(3.14159), S2(pick::<f32>((20i8 <= 39), (-474006.72686f32 - 16.369f32), (23.682f32 + (match v94 { p120 @ -32767i16..=-12641 => -57.821f32, -6077 | 0i16 | i16::MAX if false => -803996.72f32, _ => 66.52f32 }))))), 22 | 1309858356 => S2((-38.583f32 * -68.994)), 48_168_766 => S2(9.93e-17), 76u32 if (C0 != pick((0xf55bu16 >= u16::make(87029)), C0, [(C0[(v115 as usize) % 6] >> ((!-7078060256372876947i64) & 15)), 1u16, v1, add_u16((match v113 { 104_502_488i32 if (C0[(v115 as usize) % 6] == C0[(v115 as usize) % 6]) => (v1 << (-5870370187367623547i64 & 15)), -721121966..=2135950781 => v1, 0x21 | 739_731_253 | 806006776 | 1_388_847_493 if ((if (54usize >= 0b11111111111111111111111111111111) { 82.796f32 } else { 837102.4702f32 }) < -268812.428176) => (4065u16 / (513u16 | 1)), _ => C0[1] }), v1), ((' ' as u16) << (C0[(k15 as usize) % 6] & 15)), (div_u8(u8::make(67661), 109u8) as u16)])) => S2(((pick(true, (match v1 { 49_429..49433 => -4.763f32, p122 @ 0x5e..=29043 => 8.73e17f32, w123 => 68.624f32 }), 16777217.0f32) + 791905.5) + ('b124: { if ((v113 % ((v115 & 1073741823) + 1)) == v115) { break 'b124 (if false { 0.5f32 } else { pick::<f32>(true, 4294967296.0f32, -0.0f32) }); } -169714.0107f32 }))), p118 @ 46u32..=1023 => (S0 { f0: (327855.0 * ((-809846.0) + 66.416)), f1: true }).f4(pick::<Option<i16>>((!false), Some(pick(((pick::<f32>(true, 3.14159f32, 6.74e-1f32) > (match v113 { 61..0x5c => -738434.72472f32, w125 => 3.19e27f32 })) != (C0 != C0)), ((v94 & 0x3fff) + ((match v1 { 5 => v94, 65535 => v94, 31_663u16 => 5133i16, _ => v94 }) & 16383)), (i16::make(12151) >> (pick::<u8>((C0 == C0), 64u8, (128u8 ^ 0u8)) & 15)))), pick::<Option<i16>>((pick::<usize>((true > true), 44usize, 17usize) < ('b127: { if (true ^ true) { break 'b127 usize::make(63997); } (if false { 2024265654usize } else { 73usize }) })), Some(v94), None)), v1, (23 & 60), 33_554_432, "caf\u{e9}", Some(u32::MAX), [(v94 as i64), 11i64, (!(-((&v94).val() >> 1))), (-6_921_361_472_526_462_191i64 ^ i64::MAX), 1i64, 31i64], &[(52.791f32 as f32)]), _ => S2(-93.580f32) }), S2(215590.0f32)) } else { (S0 { f0: (-((if true { 1.5e-3f64 } else { (match v16 { 11_663_181_517_757_772_983 => -7.460f64, p128 @ 48..=16385973690982022625 if (0.5f64 >= pick(matches!(k15, 0u32), (if ((v16 == 0x17u64) || (p128 > v16)) { (pick::<u64>(false, v16, p128) as f64) } else { (9925.262676f64 - -58.287f64) }), (-321331.29305f64 * 180974.0f64))) => 1e10f64, _ => -39.996f64 }) }) % ('b129: { if (a0 == a0) { break 'b129 (562179.5821f64 * -204629.534f64); } -230786.8f64 }))), f1: pick((C0 != C0), ((C0 == [(C0[2] & C0[(v94 as usize) % 6]), (pick((3i8 > ((121 & 63) - (69 & 63))), v94, (match v1 { 0..1 if (-894144.15f32 >= (((2u8 & 2u8) >> (i64::make(71776) & 7)) as f32)) => v94, 96 => 1i16, 43u16..70 => v94, 0b10..=0b10111101101000 => v94, w130 => -2678i16 })) as u16), ((div_u16(v1, v1) & 127) * (v1 & 127)), C0[(v94 as usize) % 6], C0[2], 49u16]) && false), pick((true != false), false, true)) }).f4(None, (((('b131: { if (k15 <= 2) { break 'b131 C0[(v113 as usize) % 6]; } C0[(v113 as usize) % 6] }) & ((C0[(v113 as usize) % 6] & 32767) + (659 & 32767))) & 32767) + (((first(&C0[..], C0[3]) & 32767) + (first(&C0[..], ('b132: { if true { break 'b132 v1; } v1 })) & 32767)) & 32_767)), ((38 | 2147483648) - (77 & 2147483647)), (((((v115 as isize) & 1073741823) - (((611873506isize & 0x3fffffff) + (1isize & 1073741823isize)) & 1073741823)) as usize) << (v113 & 31)), "line\nbreak", ('b133: { if (a0 == E1::V0(('b134: { if (41i64 < -7346241815913933397) { break 'b134 ((-(-856712.688856f32 - -19.936f32)) * -86.474f32); } ((22i8 | (-(78i8 >> 1))) as f32) }), pick::<i32>(((62.691f32 + pick::<f32>(false, 211005.006025f32, 754945.96f32)) == 387337.297f32), v98, 584_784_864i32))) { break 'b133 Some(34u32); } Some(43u32) }), [-8_255_540_262_611_871_456i64; 6], &[(6.75e-9f32 % -81.470f32), (if ((19i8 ^ (71i8 << (v94 & 7))) < (-20 << (((23usize & 32767) * (0x21usize & 32767)) & 7))) { (-94.841f32 - ((76.869f32 % 27.735f32) / 7.21e-3f32)) } else { 3.14159f32 }), (4.98e-21f32 % (match a0 { E1::V0(p135, p136) => pick(true, 6.64e-24f32, 20.827f32), E1::V2(..) => -77.211f32, E1::V3 => 2.89e15f32, E1::V4 => 253423.2706f32, E1::V1 { x0: p137, x1: p138 } => 45.26f32 }))]) })
}

fn f6(a0: &(f64,)) -> [u16; 2] {
    match 31u64 {
        2 => {}
        3u64 => {}
        0x4 => {
            let mut v1: u32 = u32::make(26865);
        }
        5 => {
            match 6942578775104933297u64 {
                28 | 0x719c32a171b69d8c if (C0 == [('b2: { if (62i32 < 0x7e66a87) { break 'b2 ('b3: { if (48u32 <= 2868523907) { break 'b3 C0[2]; } ((C0[3] & 32767) + (u16::make(97455) & 32767)) }); } ((C0[2] & 127) * (C0[4] & 0b1111111u16)) }); 6]) => {
                    let mut v5: i64 = (-20 ^ { let b6: i64 = ((-((-17i64 / ((-6_142_274_992_797_361_157i64 & 0x3fffffffffffffff) + 1)) >> 1)) & 9_223_372_036_854_775_807i64); (b6 ^ 50i64) } ^ 3 ^ (if (i32::make(45247) >= ((1235808070 & 32767i32) * (1073741823 & 0x7fff))) { 7_785_528_368_566_606_231i64 } else { ((9223372036854775806i64 & 4611686018427387903) + ((-(pick((true | true), 0x3ci64, ((-6_016_148_268_661_440_417i64 & 4611686018427387903) + (-1061573062998422766i64 & 0x3fffffffffffffffi64))) >> 1)) & 0x3fffffffffffffff)) }) ^ (if (0xfffffffeu32 == u32::make(62529)) { ((-8i64 & 4611686018427387903) + (91i64 & 4611686018427387903)) } else { 0x7fffffffffffffffi64 }) ^ ((-9223372036854775808 & 4611686018427387903) + ((-1552695756874564578 | 28) & 4611686018427387903)) ^ (!-4_740_652_945_573_029_233) ^ 64 ^ (((((-(((-5052180467421359292 & 4611686018427387903) - (-2 & 4611686018427387903i64)) >> 1)) | -6_075_208_820_466_157_921) % (((-(((2_097_153 & 4_611_686_018_427_387_903i64) - (mul_i64(2_097_153i64, 8157537150343531894i64) & 4611686018427387903)) >> 1)) & 4_611_686_018_427_387_903) + 1)) & 0x3fffffffffffffff) - ((!i64::MIN) & 4611686018427387903i64)) ^ -3254239389949527101);
                    let mut v7: i64 = (!(78i64 ^ i64::make(282) ^ 63 ^ (if (C0 == C0) { { let b8: i64 = (-((-1967079905648471199i64 << (7i64 & 63)) >> 1)); (b8 ^ (v5 | -4997384905868226477i64)) } } else { Val::val(&v5) }) ^ (((add_i64(v5, (!v5)) & 4611686018427387903) - (v5.twice() & 4611686018427387903)) ^ 2035939320062900569) ^ v5 ^ v5.val() ^ v5 ^ (v5 ^ ((total(&C0[..]) & 4611686018427387903) + (((v5 & 2147483647) * (((33554432 & 2147483647) * (v5 & 2147483647)) & 2147483647)) & 4611686018427387903)))));
                }
                w4 => {}
            }
            let v9: i32 = ((((214_634_604 & 0x3fffffffi32) - (((1023i32 & 32767) * ((((0x20000001 | 0b1000111) & 0x7fff) * (('b10: { if (!(true ^ true)) { break 'b10 i32::make(88579); } -15i32 }) & 32_767i32)) & 32767)) & 1073741823)) & 1073741823) + (i32::make(69166) & 1073741823));
        }
        6 => {
            println!("f6 {:?} {:?} {C0:?} {:?}", C0, *a0, a0);
        }
        7u64 => {
            println!("f6 | {:+.9}", (((-99.488f32) - 176326.758327f32) + (100.0f32 + ((0x15u8 as f32) + 98.347f32)) + ((65u8 as f32) / (87i64 as f32)) + 34.452f32 + (-37.863f32 / -825644.59616f32) + pick((true || (C0[4] <= C0[0])), (-3.451f32), pick::<f32>(((82u64 >= 18446744073709551614) & (-916_409_781i32 >= 16)), (--76.824f32), -584764.6f32)) + 67.227f32 + -852987.0f32));
            let v11: S1 = pick((-2008673611i32 <= ((15i32 & -1i32) & ((-((-(i32::make(73396) >> 1)) >> 1)) & (i32::make(68363) & 9i32)))), S1(S0 { f0: a0.0, f1: true }, S0 { f0: (a0.0 + pick((!(C0 == [(if (C0 == [((C0[1] & 127) * ((if ('\t' != '0') { C0[1] } else { ((C0[0] & 0b1111111) * (C0[5] & 127)) }) & 127)), (C0[1] & C0[3]), C0[1], ((49u16 | 32768u16) - ((996_379_545usize as u16) & 32767)), C0[0], ((first(&C0[..], C0[1]) & 127) * (C0[0] & 127))]) { 62u16 } else { ((C0[0] & 127) * (89u16 & 127)) }), first(&C0[..], (15715u16 << (usize::make(30271) & 15))), (add_u16(((C0[1] & C0[5]) & C0[3]), C0[0]) >> ((94i64 | 0i64) & 15)), (C0[4] >> (((u32::make(72609) | (if false { 70u32 } else { 1u32 })) as u16) & 15)), C0[1], C0[3]])), 809336.0f64, pick::<f64>((false & true), pick::<f64>(true, a0.0, a0.0), a0.0))), f1: false }), S1(S0 { f0: (((-48.906 * a0.0) * (a0.0 / 2.36e61)) * -35.765), f1: pick(true, (!(C0 != C0)), pick(false, false, pick::<bool>((-284_916_509i32 <= 1_944_829_591), true, pick(false, true, false)))) }, S0 { f0: (a0.0 + (a0.0 - (a0.0 * (*a0).0))), f1: ((C0 != (if false { C0 } else { [((87u16 / ((((C0[0] ^ C0[3]) & 127u16) * (pick(false, C0[4], C0[3]) & 127u16)) | 1)) >> (pick((14_248_035_263_426_320_181u64 >= 2097152), (if (false ^ true) { (-1_968_807_905isize | 1_845_783_756isize) } else { ((16384isize & 1073741823) - (4isize & 1073741823)) }), -910646409isize) & 15)), (first(&C0[..], (C0[4] % ((C0[0] >> (1137591611u32 & 15)) | 1))) >> (((32767i16 & 16383) - (2047i16 & 16383i16)) & 15)), u16::make(9612), C0[0], ((C0[4] | 65u16) | first(&C0[..], C0[0])), C0[3]] })) & ((!(false & true)) != (('\n' >= '\u{3bb}') < false))) }));
        }
        8u64 => {
            let mut v12: bool = (!(C0 == [C0[0]; 6]));
        }
        9u64 => {
            if (C0 == pick((false || (C0 == C0)), [8192u16; 6], C0)) {
                match (((1u8 | 0b11101111u8) & (if (-31.6f32 != pick((false || true), -789856.9895f32, 3.14159f32)) { 216u8 } else { 0x5eu8 })) as u64) {
                    2 => {}
                    3 => {
                        println!("f6, {:?}, {:?}", *a0, *a0);
                    }
                    4 => {
                        if (((usize::make(88327) & 2147483647) + (((pick((2_481_526_420u32 == 4294967295), (21553619usize ^ 0x7fffffusize), usize::make(24933)) & 32767usize) * ((17usize & (1usize ^ pick(false, 0b0usize, 26usize))) & 32767)) & 2147483647)) == 22) {
                            return [u16::make(57208), (u8::make(46796) as u16)];
                        }
                    }
                    5 => {
                        println!("f6 {:?}", *a0);
                        let mut v13 = pick((!((i16::make(95718) != 75) | (!true))), 0x700a82cci32, pick((({ let b14: u32 = pick((C0[2] != C0[4]), 524_288u32, u32::MAX); (b14 ^ 1_955_472_879u32) } <= 2_793_152_904) && (C0 == C0)), i32::MIN, -988_212_963i32));
                    }
                    6 => {
                        let mut v15: i8 = ((({ let b16: i32 = i32::make(89901); (b16 ^ -825004084i32) } & 1073741823) + (((1073741824i32 & 1073741823) + ((-1i32 ^ (47i32 & i32::make(4607))) & 1073741823)) & 1073741823)) as i8);
                    }
                    7 => {
                        let t18: [i64; 5] = [(C0[4] as i64), 45i64, ((('b17: { if ((13i16 <= -7980) != true) { break 'b17 (-4035785305034186718i64 / ((0x2000000000000i64 & 4611686018427387903) + 1)); } 20i64 }) & 4611686018427387903) + ((0x638af55892b8b21ai64 & 52i64) & 4611686018427387903)), 59i64, pick((3.58e-28f32 == (6.74e-14 / (0.1f32 * 629628.786121))), -8_816_085_189_644_744_535i64, build::<i32>(808))];
                        print!("f6, {:?}, {C0:?}\n", t18);
                    }
                    _ => {
                        if (2133357316usize < ((0xdd4934a4 << (C0[1] & 31)) & pick(false, pick((0x24ba8ce4u32 > (91u32 & 75)), 95usize, C0.len()), (((((((90isize & 1073741823isize) + (1_342_664_300isize & 1_073_741_823)) as usize) | 2147483648) - (67usize & 2147483647)) | 2_147_483_648) - ((((2815293993usize << (1i32 & 31)) >> (6i64 & 31)) & 86usize) & 2147483647))))) {
                            match (!(C0[0] == C0[0])) {
                                true => {
                                    let mut v20: [usize; 692] = [usize::MAX; 692];
                                }
                                false => {}
                            }
                            let mut v21: f32 = pick(((false == ((((67u32 != 63) && true) || (C0 == [C0[2], (((((C0[5] / (C0[5] | 1)) | 32768u16) - (first(&C0[..], C0[2]) & 32767)) & 32767) + (C0[5] & 32767u16)), (C0[1] ^ ((((((C0[0] & 127) * (C0[5] & 127)) & 32767) + (((83u16 & 32767) + (15u16 & 32767)) & 32767)) | 32768u16) - (((if true { C0[5] } else { C0[3] }) | sub_u16(C0[0], C0[1])) & 32767))), C0[4], u16::make(4143), C0[5]])) ^ (!(((90usize & 32767) * (80usize & 32_767)) != 45)))) != false), -29805.6f32, ('b22: { if (!(false < false)) { break 'b22 (462069501isize as f32); } -31.394f32 }));
                            let v23 = 'a';
                        } else {
                            let mut v24: i32 = ({ let b25: i32 = ((14i32 & 0x3fffffff) + (((((((*a0).0 as i32) & 1073741823) - (i32::make(43952) & 1073741823)) % ((555_141_535i32 & 0x3fffffff) + 1)) | 14i32) & 1073741823)); (b25 ^ i32::make(9048)) } >> (('b26: { if (1308317361i32 > { let b27: i32 = pick::<i32>((-5446i16 != ((72 & 127i16) * (0x10i16 & 127))), 1i32, -1528744657i32); (b27 ^ i32::make(69915)) }) { break 'b26 (((sub_i8(82i8, 117i8) & 63) - (11i8 & 63)) & (54i8 >> (((283666146usize & 22usize) >> (1965447293u32 & 31)) & 7))); } ((i8::make(9954) & 7) * (pick::<i8>(true, -90i8, 73i8) & 7)) }) & 31));
                            let mut v28: Pair<Option<u64>> = (if (!(u32::make(59376) >= 3366160988)) { Pair::new(pick((v24 >= 2), None, Some((((pick((true || true), 0u32, (if true { 3212454035u32 } else { 1_044_776_671u32 })) as u64) & 2147483647) * (3824372329000360902u64 & 2147483647u64)))), None) } else { Pair { a: (match v24 { 88061441 => Some(40u64), -1 | 1 | 65 | 2147483646 => (match v24 { 46i32 => None, -3 => Some(((65u64 & 2147483647) * (((32u64 & 9223372036854775807) + (0x791d3689ddb78b5u64 & 9223372036854775807)) & 2147483647))), 54 => Some(u64::make(64719)), 28..=41 if (pick::<u8>((pick((0x463ca5a3isize > 0x3f), (a0.0 + (*a0).0), (*a0).0) != 731705.394), 174u8, ((4u8 & 127) + (pick(false, pick(false, 37u8, 11u8), 1u8) & 127))) != ((pick(true, (match v24 { 72..0x63 => 24u8, -503996032i32..-503996005 if ((((-1.0f32 * 115782.0f32) + 84.504f32) + (match v24 { -1871918894..=97 => (61.828f32 + 796670.86917f32), 4096 => 570956.539f32, 0 => 37.205f32, _ => pick::<f32>(true, 63.438f32, 86.629f32) })) != pick(((v24 < (388441969 >> (v24 & 31))) != (match v24 { _ => true, _ => false })), -46.132f32, 599772.5773f32)) => 77u8, -2_147_483_648..=0x7f6452f4 => 194u8, -145_487_979 => 61u8, 267460163 if ((('b30: { if (2880930504u32 <= 21) { break 'b30 v24; } (((v24 & 32_767) * (v24 & 32767i32)) | 68i32) }) < ((mul_i32({ let b31: i32 = v24; (b31 ^ v24) }, v24) & 1073741823) + ((!(v24 >> (108u8 & 31))) & 1073741823))) & ((((16383u16 & 127) * (C0[(v24 as usize) % 6] & 127)) <= C0[(v24 as usize) % 6]) != (match v24 { i32::MIN..0 => true, _ => false }))) => 72u8, w32 => 1u8 }), sub_u8((2497209154u32 as u8), 0x0u8)) & 7) * (pick((C0 == C0), u8::make(83490), 41u8) & 7))) => Some((if (!(pick(false, false, true) != false)) { 28u64 } else { 5_558_330_180_921_186_639u64 })), p33 @ 24..=0x5deaa3bf => Some(17433203944552441866u64), _ => Some((((255u64 << (i16::make(92529) & 63)) & 9223372036854775807) + (144115188075855873u64 & 0x7fffffffffffffffu64))) }), _ => pick::<Option<u64>>(true, Some(0x61u64), Some(pick((0b1001u8 == pick::<u8>((C0 != C0), (4294967294u32 as u8), u8::MAX)), 31u64, 62u64))) }), b: Some((((div_u64(1u64, 9856186942484860567u64) & 9223372036854775807) + (17368977847872562416u64 & 9223372036854775807)) ^ 0xf551c19de3e0ed59u64)) } });
                        }
                    }
                }
                let v35: i8 = 100;
                for i36 in -3i64..=2 {
                    let mut v37: i64 = (total(&C0[..]) ^ -1680067950623742547 ^ pick::<i64>((C0 != C0), (!('b38: { if (C0 == C0) { break 'b38 i36; } i36 })), 3_570_416_211_238_403_423i64) ^ -2 ^ ((pick((!matches!(i36, i64::MIN..72057594037927935 if (((v35 & 63) - (v35 & 63)) <= (((if (603590631i32 < ((0x5a & 1073741823i32) - (-1050275809i32 & 1073741823))) { pick((C0 != C0), (!v35), v35) } else { v35 }) & 7) * ((pick((!false), 111i8, ((v35 & 7) * (v35 & 7))) ^ ((v35 & 63) + (v35 & 63))) & 7))))), (0x265198e6i32 << (209u8 & 31)), -109881217i32) as u64) as i64) ^ i36 ^ (-((match i36 { 31 | 0x5b | 2251799813685248 | 8751427435847191613 => i36, 15 => i36, 18 if true => ((i36 & 4_611_686_018_427_387_903) - ((&v35).val() & 4611686018427387903)), -8135976583005276379..-8135976583005276329 if (55i32 >= -1905964807) => (0x11i64 << i36), _ => i36 }) >> 1)) ^ i36 ^ (6 >> (1674977971isize & 63)));
                    let v40 = S3 { f0: (if (C0 != (if (100u32 > 2121486639) { (if true { C0 } else { C0 }) } else { [((C0[(v37 as usize) % 6] & 32767) + (first(&C0[..], C0[(i36 as usize) % 6]) & 32767)), ((((((!isize::MIN) & 32767) * (85isize & 32767)) as u16) & 127) * (('b41: { if ((43u8 as char) != 'A') { break 'b41 pick((C0[(v35 as usize) % 6] > 0xf31a), (if false { C0[(i36 as usize) % 6] } else { C0[(i36 as usize) % 6] }), ((C0[3] & 127) * (C0[(v35 as usize) % 6] & 127))); } 44054u16 }) & 127)), C0[(v35 as usize) % 6], { let b42: u16 = 0x924u16; (b42 ^ pick((false > pick(true, true, false)), (((C0[3] % (C0[(i36 as usize) % 6] | 1)) | 32_768u16) - (C0[(v37 as usize) % 6] & 32767)), C0[(v37 as usize) % 6])) }, (C0[(v37 as usize) % 6] ^ (60u16 / ((0b101011isize as u16) | 1))), C0[3]] })) { pick(false, (if (false != false) { Pair { a: false, b: (C0 == C0) } } else { pick::<Pair<bool>>(false, Pair { a: true, b: true }, Pair { a: false, b: false }) }), Pair { a: false, b: false }) } else { pick::<Pair<bool>>((false != pick::<bool>(false, true, true)), Pair::new(pick::<bool>(((u8::make(93008) != 87u8) == ((false == false) && (true ^ true))), pick::<bool>((v37 > v37), pick::<bool>((0b1101111110011001100010001100101010110011111011010001111010010010u64 != 51u64), (-4561530165065155647i64 == v37), true), false), pick((11i32 < (if false { 28i32 } else { 69i32 })), (C0 != C0), (52u8 >= 191))), ((61isize >> (add_i8(15i8, v35) & 31)) < isize::make(5753))), Pair { a: true, b: true }) }), f1: [(('b43: { if ((C0 != [42u16, 42_859u16, ((sub_i32({ let b44: i32 = -2147483648i32; (b44 ^ -1014912597i32) }, -5i32) <= ((-1853465410 & 1073741823) - (i32::make(52082) & 1073741823i32))) as u16), first(&C0[..], (C0[(v37 as usize) % 6] % (first(&C0[..], C0[(i36 as usize) % 6]) | 1))), C0[2], ((C0[(v37 as usize) % 6] | 32_768) - ((((C0[5] | 32768) - (((C0[(v37 as usize) % 6] & 32767) + (76u16 & 32767u16)) & 32767)) % (C0[(i36 as usize) % 6] | 1)) & 32767))]) | true) { break 'b43 u16::make(32209); } C0[(i36 as usize) % 6] }) >= (C0[(i36 as usize) % 6] << ((0x4000u16 & (77u16 ^ C0[(v37 as usize) % 6])) & 15))); 3] };
                }
            } else if ((((if (29u8 <= 0x63) { 90u64 } else { 18042920330038700008u64 }) % ((0x17u32 as u64) | 1)) <= (((((((0b1100101101000111100010010001101011111000000011000010011101101100 | 9223372036854775808) - (8696137338857428350 & 9223372036854775807)) ^ 2) | 9_223_372_036_854_775_808u64) - (16777217u64 & 9223372036854775807)) & 9223372036854775807) + (18446744073709551615 & 9_223_372_036_854_775_807))) && (1660580902isize <= 1)) {
                let mut v45: bool = ((pick::<u32>((15364670561103741876u64 > ((31usize as u64) % (13101255351161716590u64 | 1))), 2570892354u32, ('b46: { if (((0x19981153d18d23cbi64 / ((0x5cc4ffda787892b4i64 & 4611686018427387903) + 1)) as u32) == ((pick::<u32>(false, 50u32, 12u32) | 2_147_483_648u32) - (u32::make(51221) & 0x7fffffff))) { break 'b46 3307089385u32; } 0xeu32 })) < u32::make(14973)) & (0x11usize >= ((4_007_304_611 % (('b47: { if (((516446287i32 & 1_073_741_823) + (-437_805_290i32 & 0x3fffffff)) < -1707533072) { break 'b47 0x865c7656usize; } 2715323249usize }) | 1)) | C0.len())));
                'l49: for i48 in 4usize..=6usize {
                    print!("f6 | {:?} | {:>7} | {C0:?} | {:0<10}\n", v45, v45, v45);
                    let mut k50: u32 = 0;
                    while k50 < 5 {
                        k50 += 1;
                        match i48 {
                            5..=2_562_427_401usize => {
                                let mut v45: usize = (2_331_709_378 ^ usize::make(88392) ^ (match v45 { true => (i48 ^ ((i48 / (i48 | 1)) << (u64::make(99397) & 31))), true => i48, false => 0x2usize, p53 => ((i48 | 2147483648) - ((match v45 { true if v45 => i48, _ => 28usize }) & 2147483647)) }) ^ (i48 << ((pick((C0 != C0), ((('Q' as i32) & 32767) * (i32::make(19217) & 32767)), (39i32 | -1461220515i32)) << (70u16 & 31)) & 31)) ^ i48 ^ usize::make(39735) ^ i48 ^ (((170_549_555isize & 1073741823) - (0x57isize & 1073741823)) as usize) ^ i48 ^ pick::<usize>(matches!(k50, 87), i48, i48) ^ C0.len());
                            }
                            _ => {
                                let v55: u16 = ((u16::make(6178) | 0x8000) - (C0[3] & 32767));
                            }
                        }
                    }
                    let v56: usize = (i48 * (({ let b57: usize = ({ let b58: usize = { let b59: usize = i48; (b59 ^ (if v45 { i48 } else { i48 })) }; (b58 ^ i48) } / (i48 | 1)); (b57 ^ (i48 - (((i48 | i48) | 2147483648) - (i48 & 2147483647)))) } & 32767) * (((i48 / (pick::<usize>((!(v45 || false)), i48, (build::<u64>(807) as usize)) | 1)) ^ i48) & 0b111111111111111)));
                }
                if ((59.128f64 - ((0b1010110i16 as f64) * (-(match v45 { true => (*a0).0, false => 534957.4997f64 })))) < pick(((C0 == C0) ^ (199u8 > u8::make(57525))), pick(v45, 233863.88f64, pick((C0 != C0), pick((54i16 != i16::make(51416)), a0.0, (((*a0).0 + a0.0) * a0.0)), 35.759f64)), 91.221f64)) {
                    let v60: i8 = ((76 & 63) + (83i8 & 63i8));
                    let v61: u16 = (((C0[(v60 as usize) % 6] ^ first(&C0[..], 48_697u16) ^ 0b100000000001u16 ^ mul_u16(C0[(v60 as usize) % 6], C0[(v60 as usize) % 6]) ^ C0[(v60 as usize) % 6] ^ (((add_u16(C0[3], 7u16) & 127u16) * (first(&C0[..], C0[(v60 as usize) % 6]) & 127)) | C0[(v60 as usize) % 6]) ^ (89 << ((-(pick((-636536863isize <= -11isize), v60, v60) >> 1)) & 15)) ^ pick((((C0[(v60 as usize) % 6] <= 59) && (-459811237isize >= -3)) != v45), C0[(v60 as usize) % 6], ((pick(v45, C0[2], C0[(v60 as usize) % 6]) ^ (1.0f32 as u16)) | (((C0[(v60 as usize) % 6] & 32767u16) + (C0[(v60 as usize) % 6] & 32767)) >> (2885749027usize & 15)))) ^ (if (C0 != pick((!v45), [(match v45 { false => C0[(v60 as usize) % 6], true => C0[(v60 as usize) % 6], false if (C0 == C0) => 20_467u16, _ => 70u16 }), ((('b63: { if (C0 != C0) { break 'b63 pick::<u16>((45u8 <= 16), 35196u16, C0[4]); } C0[(v60 as usize) % 6] }) & 127) * (C0[(v60 as usize) % 6] & 127)), C0[(v60 as usize) % 6], add_u16(first(&C0[..], C0[(v60 as usize) % 6]), u16::make(94580)), first(&C0[..], C0[(v60 as usize) % 6]), (if (2i16 < ('b64: { if matches!(v60, 6) { break 'b64 28_452i16; } 7i16 })) { C0[(v60 as usize) % 6] } else { 24966u16 })], [((((C0[2] & 32767u16) + (C0[3] & 32767)) & 127) * (pick(((-79.140f32 % 76.177f32) == (7.14e-16 * -75.199f32)), first(&C0[..], { let b65: u16 = C0[(v60 as usize) % 6]; (b65 ^ C0[(v60 as usize) % 6]) }), u16::make(57789)) & 127)), (0i64 as u16), ((((C0[(v60 as usize) % 6] | 32768) - (C0[(v60 as usize) % 6] & 0b111111111111111)) & 127) * (pick::<u16>(((v60 <= 94) != (!v45)), (C0[1] & C0[(v60 as usize) % 6]), C0[(v60 as usize) % 6]) & 127)), C0[(v60 as usize) % 6], (false as u16), C0[3]])) { C0[(v60 as usize) % 6] } else { ((pick(false, 2091627066i32, 1_083_970_306i32) > ((1_620_339_575 & 0b111111111111111111111111111111) - (72 & 1073741823))) as u16) })) & 32767) + ((false as u16) & 32767));
                    let mut v66: i64 = (('b67: { if (0x56i32 != (0x58u64 as i32)) { break 'b67 (!17i64); } 37i64 }) ^ 15i64 ^ Val::val(&v61) ^ ((144115188075855872 & 4_611_686_018_427_387_903) - (((0xfisize as i64) / (((15i64 % (((match v61 { 0xd if (1049163423usize == ((262565904 << (0usize & 31)) ^ (2038793784usize ^ pick((1i64 > 31i64), 0usize, pick(v45, 22usize, 0b101010usize))))) => 14i64, _ => 85i64 }) & 4611686018427387903) + 1)) & 4_611_686_018_427_387_903) + 1)) & 4611686018427387903)) ^ 79i64 ^ 76 ^ (&v60).val());
                } else {
                    let v45: i64 = (35184372088831 ^ (('b71: { if ((i16::make(39638) >> (43u8 & 15)) < 84) { break 'b71 ((-819737811799394743i64 & 4611686018427387903) + (((53i64 & 4611686018427387903) - (-6275670160624683103i64 & 4611686018427387903)) & 4611686018427387903)); } ((-((i64::MIN / ((63i64 & 4611686018427387903) + 1)) >> 1)) >> ((13u64 / ({ let b72: u64 = 88u64; (b72 ^ 76u64) } | 1)) & 63)) }) ^ 6_203_887_091_131_480_413 ^ 6 ^ ((({ let b73: i64 = 3344102467548520890i64; (b73 ^ pick::<i64>(false, -1529571981716341738i64, -321411746267072285i64)) } & 2_147_483_647) * (6116599374141184620i64 & 2147483647)) | (!(73 << (0u64 & 63)))) ^ -19 ^ -3015199670545000306 ^ 426199319184735672 ^ -9223372036854775808 ^ 0x27));
                    let mut v74: usize = ((((usize::make(90547) >> (-1isize & 31)) | 2147483648) - (('b75: { if (((1u32 & 32_767u32) * (4294967294u32 & 0x7fff)) > 28) { break 'b75 54usize; } pick(((a0.0 != a0.0) || (84u64 != 9u64)), 1_367_828_612usize, pick((C0 == C0), 2035619803usize, 0x4655bfa5usize)) }) & 2147483647)) ^ C0.len() ^ 1_523_952_944 ^ ((85u8 as char) as usize) ^ 99 ^ ((67_108_865 | 0x80000000) - (((div_usize((1_825_446_958usize << (36u64 & 31)), 3_690_180_438usize) ^ 667629045) ^ (1isize as usize)) & 2147483647usize)) ^ pick::<usize>(true, ('b76: { if ((51i64 & (0x6usize as i64)) == { let b77: i64 = v45; (b77 ^ pick(true, v45, v45)) }) { break 'b76 ((2u16 / (5u16 | 1)) as usize); } 3usize }), usize::make(65562)) ^ ((97 | 2147483648usize) - (('b78: { if false { break 'b78 (3124452166usize ^ usize::make(0)); } 1385845062usize }) & 2147483647)) ^ pick::<usize>(((2046858272u32 | 74u32) != 0x4e), (2007932392isize as usize), pick((8u64 != 12534807343172038199u64), (17u8 as usize), 0xec15daf5usize)) ^ ((20 & 2_147_483_647) + (pick::<usize>(false, 2127470045usize, 2_895_730_872usize) & 2147483647)) ^ 89 ^ ((1879545598 & 0x7fffffff) + (1_767_323_620 & 2147483647)));
                }
            } else {
                let v79: u64 = (92 & (add_u64(7425903486530350254u64, 5_223_802_116_173_502_860u64) ^ pick((pick((true & true), 11i32, (-1284834702i32 ^ 462334783i32)) >= ((0x50dd9f69 & 1073741823) - (((262143i32 & 32767) * (78i32 & 32767)) & 1073741823))), ((pick((false ^ true), (2_481_581_016_481_774_731u64 >> (0isize & 63)), pick(false, 75u64, 24u64)) | 9223372036854775808) - (97u64 & 9223372036854775807)), ((pick::<u64>((-9_223_372_036_854_775_807i64 > -13i64), 524287u64, 0b1111110111011011101100010010011000111100001010010011110101010101u64) & 9_223_372_036_854_775_807) + (73u64 & 0b111111111111111111111111111111111111111111111111111111111111111))) ^ 93u64 ^ (70 / (pick((!(1i16 <= 96)), ((2.0f32 as u64) ^ 2428763275787832983u64), 83u64) | 1)) ^ 31 ^ 843441511212959046 ^ ((661_346_479isize as u64) << (55u64 & 63)) ^ 13879644538741353187));
            }
        }
        10 => {}
        _ => {
            let v80: u64 = 16_023_371_195_168_879_184;
        }
    }
    'l82: for i81 in 0x5u32..9 {
        let mut v83: Result<i32, i32> = Ok(-11i32);
        match i81 {
            0..6 => {
                for i86 in 19u64..22 {
                    let v87: u32 = (if (('b88: { if true { break 'b88 (((2u8 & (0i8 as u8)) & 127u8) + (254u8 & 127)); } 97u8 }) >= ((if false { 1u8 } else { (match v83 { p89 if (C0 == pick::<[u16; 6]>((((if true { i86 } else { i86 }) >= i86) & (-52452153682383212i64 > ((-7047349326250766503 & 4611686018427387903) - (68 & 4611686018427387903)))), C0, C0)) => 0x21u8, Ok(_) => { let b93: u8 = 240u8; (b93 ^ 95u8) }, Err(p90) if (!(((34u8 / (70u8 | 1)) as char) != ({ let b91: u8 = 0u8; (b91 ^ 0xfeu8) } as char))) => ((172u8 & 7) * (31u8 & 7)), _ => ((24u8 & 127) + (27u8 & 127)) }) }) << (i8::MAX & 7))) { i81 } else { ((((i81 & 2147483647) + (i81 & 2147483647)) | 2147483648) - (sub_u32(0u32, (div_u32(i81, 0u32) ^ ((((i81 & 32767) * (i81 & 32767)) & 2147483647) + (i81 & 2147483647)))) & 2147483647)) });
                    let v94: Result<(i8,), i32> = Ok((78i8,));
                    let mut k95: u32 = 0;
                    'l96: while k95 < 0 {
                        k95 += 1;
                        println!("f6, {}, {}, {:?}", i81, i81, v94);
                        let mut v97: u64 = (i86 & (('b98: { if (39i16 > (((((-18 | 43) & 16383) + (32193 & 16383)) & 16383) + (mul_i16(-30_864i16, 16_384i16) & 16383))) { break 'b98 ((i86 & 9_223_372_036_854_775_807) + ((pick::<u64>((!true), i86, pick(true, i86, 4398046511104u64)) << (Val::val(&k95) & 63)) & 9_223_372_036_854_775_807u64)); } (pick((-2147483647i32 <= ((1473552120 & 1073741823) - (99 & 1073741823))), -15i32, 67i32) as u64) }) ^ i86));
                        let v99: Result<i8, i32> = Ok((116i8 & -15i8));
                    }
                }
            }
            0..2445570143 if (((((pick::<bool>(false, true, false) as i16) & 16383) + (('b84: { if (!false) { break 'b84 76i16; } 56i16 }) & 16383)) ^ 7i16) < (1082 / (((-((((i16::MIN & 127) * (13978 & 127)) / (((-28803 & -10_613) & 16383) + 1)) >> 1)) & 16383) + 1))) => {
                let mut v83: S0 = S0 { f0: ('b101: { if (i81 >= (i81 ^ i81)) { break 'b101 86.919f64; } ('b102: { if (v83 == v83) { break 'b102 ((match i81 { 0x5a | 0x200u32 => (*a0).0, 71u32..=919_368_025 => -11.142f64, 656497085 => (*a0).0, w103 => (*a0).0 }) * (*a0).0); } (match i81 { p104 @ 43u32..=4_294_967_294u32 => a0.0, 0x10001u32..=1_683_637_381 => a0.0, p105 @ 0x64..=3388189018 => a0.0, w106 => -12.142f64 }) }) }), f1: false };
            }
            0 => {
                let mut v107: Result<char, u8> = Err((((254u8 ^ (({ let b108: u8 = 5u8; (b108 ^ 0b10000000u8) } & 127) + (0x8eu8 & 0b1111111u8))) & 7) * ((if (C0 == C0) { 71u8 } else { 22u8 }) & 7)));
                match &C0[..] {
                    [p109, p110, p111, p112, ..] => {
                        'l118: for i117 in 9usize..0b1110 {
                            let mut v119: i32 = ((16 & 1073741823) + (84 & 1_073_741_823));
                            let mut v120: u64 = ('b121: { if ((((first(&C0[..], ('b122: { if (v119 != 1) { break 'b122 pick::<u16>(true, *p110, 39974u16); } *p109 })) & 32767) + (97u16 & 32767)) >= (24 & *p111)) | ((false | (((&p110).val() | (-3_842_590_613_384_271_710i64 >> (*p112 & 63))) >= ((pick::<i64>(false, -4_526_484_711_333_912_381i64, 8_499_354_990_572_599_638i64) & 2147483647) * ((v119 as i64) & 2147483647)))) | (0x4ei32 >= (!i32::make(i81))))) { break 'b121 60u64; } pick((pick((usize::make(i81) != i117), (((0b0u8 & 7) * (38u8 & 7)) ^ 37u8), 40u8) <= (164 >> (i81 & 7))), 0x4ea8a2ef1e7a8491u64, ((18_311_848_881_849_031_466u64 & 2147483647) * (58u64 & 2147483647))) });
                        }
                    }
                    [_] => {
                    }
                    [_, p113, _, r115 @ .., p114] => {
                    }
                    [_, p116] => {
                    }
                    _ => {
                    }
                }
            }
            _ => {}
        }
    }
    [C0[3], 32u16]
}

impl S0 {
    fn f4(self, mut a0: Option<i16>, a1: u16, a2: usize, a3: usize, a4: &'static str, a5: Option<u32>, a6: [i64; 6], a7: &[f32]) -> S2 {
        let mut v1: u8 = (if (a4 != "0123456789") { ('b2: { if ((!((pick(self.f1, -7543i16, -5544i16) > ((31090 & 127) * (-1 & 127))) | matches!(a3, 3_089_866_891usize..3089866902usize))) || self.f1) { break 'b2 97u8; } 43u8 }) } else { 4u8 });
        let mut v3: [bool; 6] = [true; 6];
        let mut v4: i32 = i32::make(65612);
        let v5: Result<u16, E1> = Ok(div_u16(u16::make(74196), C0[(a1 as usize)]));
        let mut v6: Option<[u32; 4]> = ('b7: { if (match a2 { 60usize => true, _ => false }) { break 'b7 Some(pick::<[u32; 4]>((76u64 < u64::make(74662)), [31u32, (((((self.f0 as u64) & 9223372036854775807) + ((a6[5] as u64) & 9223372036854775807)) & ((3146380677468426546u64 | 9223372036854775808) - (((26u64 | 9223372036854775808) - (11696905317117604003u64 & 0b111111111111111111111111111111111111111111111111111111111111111)) & 9223372036854775807))) as u32), 513u32, (0x56u32 % (((3640720738u32 & 32_767) * ((3u32 / (37u32 | 1)) & 32767)) | 1))], [pick(v3[a2 % 6], u32::make(99448), (32u32 & (88u32 | 45u32))), ('b8: { if (self.f1 && ((v1 % (v1 | 1)) >= v1)) { break 'b8 91u32; } 8u32 }), ('b9: { if (div_i32(pick::<i32>(self.f1, v4, v4), v4) <= (((-31_844_841 / ((2086232428 & 1073741823i32) + 1)) & 1_073_741_823) + (v4 & 1073741823))) { break 'b9 0x50u32; } pick::<u32>((true ^ (13.441f64 > self.f0)), 1023u32, 578214603u32) }), (0xfe35199fu32 | pick::<u32>((a6[4] != a6[a2 % 6]), (pick(false, v4, v4) as u32), (((match a1 { 32_768 => 0xffffffffu32, p10 if (((if (' ' > '\u{7f}') { ((4070750634u32 & 32767) * (34u32 & 32767)) } else { 0x9u32 }) / (9u32 | 1)) > { let b11: u32 = (99u32 >> (p10.twice() & 31)); (b11 ^ 0xfffffffeu32) }) => 3_002_057_649u32, _ => 1u32 }) & 2147483647) + (2440174484u32 & 2_147_483_647))))])); } None });
        let v13: &'static str = a4;
        let mut v14: i64 = (((a6[(v4 as usize) % 6] / ((build::<i16>(910) & 4611686018427387903) + 1)) & 4611686018427387903) + ((a6[(v4 as usize) % 6] & (true as i64)) & 4611686018427387903));
        let mut k15: u32 = 0;
        let v17: bool = 'l16: loop {
            k15 += 1;
            if k15 > 4 {
                break 'l16 (!((((u64::make(93615) & 2_147_483_647) * ((if (v4 == v4) { pick(v3[(k15 as usize) % 6], 100u64, 1931019314261755397u64) } else { (99u64 / (72u64 | 1)) }) & 2147483647)) >= (((82isize as u64) & 9223372036854775807) + (('b18: { if (self.f1 != self.f1) { break 'b18 2199023255553u64; } (12528764464950983946u64 & 9u64) }) & 9223372036854775807))) == matches!(k15, _)));
            }
            match k15 {
                0b10u32 => {
                    let None = a0 else { return S2(a7[a3 % a7.len()]); };
                }
                3u32 => {}
                4 => {}
                _ => {}
            }
        };
        println!("f4 {:#?} {:?} {:E} {self:?}", a7, a7, sub_i64(first(&a6[..], { let b19: i64 = ((match v17 { true => v14, false => 85i64 }) - v14); (b19 ^ a6[(a1 as usize) % 6]) }), (match a5 { Some(0) => pick((a6[a3 % 6] <= (v1 as i64)), ('b22: { if (14_577_951_370_507_052_582u64 <= 8985348438516335539) { break 'b22 2i64; } a6[a2 % 6] }), (-9_223_372_036_854_775_807i64 | v14)), Some(_) => a6[a3 % 6], Some(49..76) => a6[(v1 as usize) % 6], Some(1048575) => (((build::<u32>(482) & 4611686018427387903) + (v14 & 4611686018427387903)) & Val::val(&v1)), Some(p20) => (v14 / (((if (v17 != self.f1) { (a6[4] ^ v14) } else { v14 }) & 4611686018427387903) + 1)), _ => a6[(a1 as usize) % 6] })));
        pick((((match a5 { _ => pick(v17, ((v4 & 32767) * (v4 & 32767)), i32::make(53888)) }) != v4) | (((((a6[(k15 as usize) % 6] & 4611686018427387903) - ((a7[(v4 as usize) % a7.len()] as i64) & 4611686018427387903)) & 2147483647) * (v14 & 2147483647i64)) != 0x3e100ebbac32f02f)), S2(((match v14 { p23 => a7[a2 % a7.len()] }) + ((a3 % (a3 | 1)) as f32))), S2((a7[a2 % a7.len()] / 54.795)))
    }
}

fn main() {
    let mut m1: S2 = S2(-31.666);
    let mut m2: E1 = E1::V4;
    let r3: Result<Pair<u16>, &'static str> = f0(&mut m1, 82u16, &E1::V3, Some((((-48.610f32 - -30.461f32) + ((i64::make(47886) as f32) + (32.885f32 % (0u8 as f32)))), 33u64, false)), pick((((-171364546831869441i64 < 4) > true) | (!(false <= (false == true)))), 4.785f64, 1.58e32f64));
    println!("f0 -> {:?}", r3);
    let r10: Result<Pair<u16>, &'static str> = f0(&mut m1, (C0[4] & (pick::<u16>(((!-78i8) > (38 << (32u8 & 7))), ('b4: { if (C0 != C0) { break 'b4 C0[0]; } first(&C0[..], C0[4]) }), 22u16) | first(&C0[..], 0u16))), &m2, None, (333162.29991 % (match m2 { E1::V1 { .. } => 0.3f64, E1::V4 => pick((0xa2407b9au32 > 18), -39.123f64, -41.943f64), E1::V3 => pick(true, 1e10f64, (match r3 { Err("x y z") => -678236.0f64, _ => 922472.7204f64 })), E1::V0(..) => 82.790f64, E1::V2(..) => (pick::<f64>(false, 10.746f64, 0.602f64) * 230429.72f64) })));
    println!("f0 -> {:?}", r10);
    let r11: (Option<u16>,) = f1();
    println!("f1 -> {:?}", r11);
    let r12: (Option<u16>,) = f1();
    println!("f1 -> {:?}", r12);
    let r14: Option<(u64, u16)> = f2(Some((((((67108863u64 & 2147483647) * ((0x10i64 as u64) & 2147483647)) & 2_147_483_647) * (0x3u64 & 2147483647)) % ((0b111001u64 | 2_610_281_190_731_545_513u64) | 1))), (if (m1.0 == (pick((50u8 == 0x1f), pick::<f32>(false, 26.241f32, m1.0), m1.0) % (match r11 { (Some(p13),) if (16777216usize > 95) => m1.0, (_,) => 6.27e-2f32 }))) { "\u{1F600}!" } else { (if (r12 == (if (17u64 >= 62) { (r12.0,) } else { (r11.0,) })) { "\u{1F600}!" } else { "caf\u{e9}" }) }));
    println!("f2 -> {:?}", r14);
    let r15: Option<(u64, u16)> = f2(None, "ABCdef");
    println!("f2 -> {:?}", r15);
    let r16: E1 = f3();
    println!("f3 -> {:?}", r16);
    if ((!('b17: { if (20i32 != 93) { break 'b17 30i8; } (-13i8 % ((-56i8 & 63) + 1)) })) >= ((C0 == C0) as i8)) {
        if let (None,) = r12 {
            print!("main, {m2:?}, {:?}\n", r15);
            let mut v18: [i64; 2] = [{ let b19: i64 = 287_340_301_212_864_646i64; (b19 ^ 0x24i64) }; 2];
        } else {
            let mut v20: i16 = ((div_i16(65i16, 7083i16) & 16383) + ((((!(32_767 ^ (48 & 73i16))) | -15) ^ 15 ^ (({ let b26: i16 = (if (!true) { (-23790i16 >> (29u32 & 15)) } else { (-(9613i16 >> 1)) }); (b26 ^ (if true { (4i16 << (-11i8 & 15)) } else { -67i16 })) } & 16383) - (64 & 16383)) ^ (((-(98isize >> 1)) | 1458843475isize) as i16) ^ (0 & ((((((24440 & 127) * (0b101001101001101 & 127)) & 16383) - ((28i16 & 2047) & 16383)) & 16383) - (16251 & 16383))) ^ (((i16::make(87634) ^ ((12 & 16383) + (0x11 & 16383))) & 127) * (((((i16::MAX & 16383) + (((95 & 16_383) + (513 & 16383)) & 16383)) & 16383) + (-1 & 16383)) & 127)) ^ -31_573 ^ ((53 & 0b11111111111111) - (9 & 16383)) ^ 64 ^ (match r11 { (None,) if ((!(div_i64(1i64, (0xdcc74e04d4f85283u64 as i64)) | (((0x1a8bi16 as i64) & 4611686018427387903) + (((61i64 & 4611686018427387903) - (0i64 & 4611686018427387903)) & 0x3fffffffffffffff)))) < 7368034140785495529) => -10840i16, (Some(_),) => 52i16, (Some(0..8),) => -32767i16, _ => (((if false { 82i16 } else { 1i16 }) & 16383) + ((match r16 { E1::V0(p28, i32::MIN | 25 | 460564551) => 16694i16, E1::V0(p29, p30) => 4196i16, p31 => -20243i16 }) & 16_383i16)) }) ^ -32_768i16 ^ ((((79 & 16383) - (-4826 & 16383)) & 16_383i16) + (-12892 & 0b11111111111111))) & 16383));
            let v32: usize = (((((0x29 | ((0xffffffff & 32767) * ((((0b100011110000001010011110110111 / (2_284_103_918 | 1)) ^ (0x33 >> (0u8 & 31))) >> (((match r10 { Ok(p33) => C0[(v20 as usize) % 6], Ok(p34) => p34.a, Err(p35) => C0[3], Ok(_) => C0[(v20 as usize) % 6], w36 => C0[(v20 as usize) % 6] }) ^ C0[0]) & 31)) & 32767))) & 2147483647) + (0xd2b3c7ba & 0x7fffffff)) & 2147483647) + (21 & 2147483647));
        }
    } else if ((4173691044u32 != 27) || ((1246683723i32 >= i32::make(44937)) < ((87usize as f32) < m1.0))) {
        let v37: u8 = u8::make(90513);
        for i38 in 0..C0.len() {
            match r14 {
                Some((p39, _)) if ((if matches!(r3, Err("back\\slash")) { (-1490708055i32 & 2_034_169_675i32) } else { 45i32 }) > { let b40: i32 = add_i32(17i32, ('b41: { if (i38 != i38) { break 'b41 0i32; } pick::<i32>(false, 21i32, 0x5ai32) })); (b40 ^ i32::make(99138)) }) => {
                    if (0x5u64 > ('b45: { if (pick(((!true) && (-1_844_742_513i32 > -16)), 60u32, ((87u32 & 32767) * ((if true { 2240859442u32 } else { 2u32 }) & 32767))) != 3_165_975_134) { break 'b45 ((((match p39 { p46 => p39 }) | p39) & 9_223_372_036_854_775_807) + ({ let b47: u64 = p39; (b47 ^ 18_446_744_073_709_551_614u64) } & 9223372036854775807)); } p39 })) {
                        continue;
                    }
                    let Err(p48) = r10 else { break; };
                }
                Some(_) if (match r15 { Some((18446744073709551601..18_446_744_073_709_551_614, ..)) => true, _ => false }) => {}
                Some(p42) => {
                    let v49: S2 = S2(m1.0);
                    let mut v50: (Option<i32>, f64, Result<u8, u8>) = pick(matches!(r16, E1::V3), (pick::<Option<i32>>(((!i64::make(26157)) == 0x3e5b63e54639bfa5), Some((pick(((48i8 == 0xd) || (m1 != m1)), ((33i32 % ((-7i32 & 1073741823) + 1)) / ((-858_277_940i32 & 0b111111111111111111111111111111) + 1)), -1_361_374_039i32) ^ (((54i32 & 1073741823) + (2147483646i32 & 1073741823)) / ((-293460211i32 & 0b111111111111111111111111111111) + 1)))), (if (!true) { Some(((((match p42 { (_, 67) if (0x126c2b3fi32 != (match v37 { 32u8..0x43 => 26i32, 73 | 74u8 | 100 | 173 if ((total(&C0[..]) >= ('b51: { if (false == true) { break 'b51 8_424_118_115_882_750_214i64; } ((-8215848543486905348i64 | 3_585_677_416_259_503_929i64) >> (30u8 & 63)) })) == (match r15 { Some((3362725918558548464, 8u16 | 57 | 0x49)) => true, _ => false })) => pick((49i32 == i32::MAX), 152942609i32, 17i32), 2 | 11 | 17 | 142 => 42i32, 17u8 | 70 => 0b100i32, _ => ('b53: { if matches!(r15, None) { break 'b53 11i32; } 1024i32 }) })) => 44i32, (91u64 | 268435455 | 12_846_784_759_602_683_643 | 13725276619571007058, p54) => 67i32, (_, 1) if (m1.0 == pick((true == (!(r15 != Some(pick::<(u64, u16)>((usize::make(96463) >= 13usize), (match r15 { Some(p55) if (18179480972755172118u64 == ((u64::make(22488) | 18446744073709551615) & (p42.0 / (p42.0 | 1)))) => (if true { ((p42.0 >> (u64::make(20724) & 63)), ((C0[i38 % 6] & 127) * ((((C0[3] >> (11u32 & 15)) | 0b1000000000000000) - (p55.1 & 32767)) & 127))) } else { p42 }), _ => (match r15 { None => p42, p57 => p42 }) }), p42))))), -64.499f32, (m1.0 % pick::<f32>((62isize <= -1_937_228_659isize), (v49.0 + v49.0), pick::<f32>(true, v49.0, m1.0))))) => 98i32, w58 => 3i32 }) ^ 0x56i32) & 1_073_741_823) - (0x3e17b39bi32 & 1_073_741_823))) } else { (if (!false) { None } else { None }) })), 95731.3f64, Err((((('b59: { if (80i32 <= -3) { break 'b59 8u8; } v37 }) | 128) - (v37 & 127)) % (v37 | 1)))), (Some(1220411653i32), (match v37 { p60 if (((-88611.5f64 + pick((m1.0 < v49.0), (--146156.56f64), pick(true, 72.103f64, -85.867f64))) == -56.812) & (pick((((25i8 & 63) - (-43i8 & 63)) <= 125i8), (34i8 as f64), -832260.88743f64) <= 974932.85934)) => (if (p42.1 == C0[(v37 as usize) % 6]) { (-3.521f64 / 6.13e-178f64) } else { (p42.1 as f64) }), 0x19..=80u8 => 6.38e11f64, w61 => 37.816f64 }), Err((v37 & (u8::make(92225) ^ v37)))));
                }
                Some((p43, 62 | 0x8001)) => {}
                Some((85 | 131_072 | 72057594037927936 | 13316233956486806094, ..)) => {
                    if (m1.0 >= m1.0) {
                        let mut v62: E0 = E0::V0(('b63: { if (match r10 { Ok(Pair { a: 5080 | 0x638f | 61121, b: _ }) => true, _ => false }) { break 'b63 (if (1813131000u32 != 86) { (u32::make(24931) >> (18u64 & 31)) } else { u32::make(38579) }); } ((1402097764u32 | 2147483648) - (0xf72178e4u32 & 2147483647)) }), ((match v37 { 92u8..=254 => pick(false, 25.551f64, 73.325f64), 87u8..=205 => pick(true, -22.273f64, 5.12e51f64), p64 @ 13..=47 => (2.66e118f64 * -66.310f64), 3 | 51 | 57 if matches!(i38, _) => pick::<f64>(true, -867435.4753f64, 1.262f64), _ => -131987.31359f64 }) as i64), (40 / (((0x51 ^ 126) & 63i8) + 1)));
                        match v62 {
                            E0::V0(3u32, 0..=1027731683322533617i64, _) if (!(-7i8 >= 23)) => {
                                let mut v37: i32 = 32_768;
                            }
                            _ => {}
                        }
                        let v37: i8 = add_i8(div_i8(((-30i8 & 63) + ((51i8 & 9i8) & 63)), (match v37 { 60..=96 => { let b70: i8 = (pick(false, 12i8, -128i8) | 78i8); (b70 ^ mul_i8(pick::<i8>(true, 68i8, 25i8), -60i8)) }, w69 => ((i8::MAX & 0x3f) - (((((-31i8 & 63) - (-14i8 & 0x3f)) & 63) + (((-34i8 & 7) * (0x9i8 & 7)) & 63)) & 63)) })), (pick(true, ((-1i8 >> (i38 & 7)) | pick(('a' == pick::<char>(false, '"', 'a')), ((8i8 & 7) * (41i8 & 7)), 79i8)), 25i8) | (((((((if false { 42i8 } else { 33i8 }) ^ 67i8) & 63) + (pick::<i8>((false < true), 48i8, i8::make(46062)) & 63)) & 63) - ({ let b71: i8 = (pick::<f64>(false, 18.833f64, 9.40e109f64) as i8); (b71 ^ 103i8) } & 63)) ^ { let b72: i8 = (0i8 ^ pick((0x4000i16 >= 26_565), ((-75i8 & 63) - (-57i8 & 0b111111)), -84i8)); (b72 ^ i8::make(72827)) })));
                    }
                }
                w44 => {
                    let v73: i64 = (i64::make(9185) ^ 2 ^ i64::make(44473) ^ ((4194303 & 2_147_483_647) * (0b10000000000000000000000000000 & 2_147_483_647)) ^ ((0b10000000000000000000000000000001 & 2147483647) * (-20 & 2147483647)) ^ (&i38).val() ^ build::<u64>(218));
                }
            }
            let mut v74 = (v37 as char);
            let mut k75: u32 = 0;
            let v76: i16 = loop {
                k75 += 1;
                if k75 > 3 {
                    break pick(((((!(!true)) != false) & (!((v37 | v37) >= v37))) | (('\u{7f}' as i64) > -5267421441019394729)), pick::<i16>((-28_943i16 <= ((pick::<i16>(false, 15i16, -9i16) | 50i16) / (((-4 & 10215) & 16383) + 1))), 36i16, (!(0x7a3di16 >> (i38 & 15)))), ((3i16 & (-((i16::make(38569) & 32_766i16) >> 1))) / ((('b77: { if matches!(r16, E1::V4) { break 'b77 ((-30_495i16 & 16383) - ((((-626_083_232isize & 32767) * (36isize & 32767isize)) as i16) & 16383)); } 1i16 }) & 16383) + 1)));
                }
                let mut v78: i8 = ((46 & 63i8) + ((match r12 { (Some(_),) => (0x4ei32 as i8), (Some(p79),) if (0.5f32 == m1.0) => (if (-72i8 < i8::make(15718)) { ('b81: { if (k75 < (0xd777d41e % (74u32 | 1))) { break 'b81 -15i8; } pick((-8isize > -1666222807), 64i8, -28i8) }) } else { 47i8 }), (Some(1..=30),) => (-((-(i8::MIN >> 1)) >> 1)), (None,) if false => (i8::make(40836) & (!(match k75 { 539_962_729..539962764 => 125i8, 6u32 => 2i8, w82 => 50i8 }))), _ => 0x7i8 }) & 63));
            };
        }
        if (m2 == pick((match r15 { Some((2049 | 2995234079107069280 | 7274234190817330397u64, 24549u16..24561u16)) => true, _ => false }), m2, E1::V4)) {
            let v83 = (if (0x68cdi16 > (!(match r14 { Some(p84) if ((0.3f64 >= pick((match r14 { Some(_) => true, _ => false }), pick((true | false), -37.758f64, pick::<f64>(false, 42.102f64, 89.853f64)), -899490.0f64)) && (pick::<bool>((u64::make(29613) != p84.0), (false == (-32_767i16 <= -19)), ('b85: { if (!false) { break 'b85 false; } false })) >= (C0[(v37 as usize) % 6] <= pick::<u16>((false && false), 1u16, div_u16(C0[(v37 as usize) % 6], p84.1))))) => { let b89: i16 = 33i16; (b89 ^ 0x378ci16) }, Some(p86) => 33i16, Some(p87) => -6900i16, _ => (match r16 { E1::V0(p90, _) => -25036i16, E1::V2(p93) => -25338i16, E1::V1 { x0: p91, x1: p92 } => 89i16, E1::V3 => 43i16, E1::V4 => 0b101i16 }) }))) { E0::V1(((m1.0 / pick((match m2 { E1::V1 { x0: _, x1: _ } => true, _ => false }), m1.0, (m1.0 * 0.3f32))) + 262802.298688), (match m2 { E1::V4 => ('b99: { if (8_388_607usize != 3975847806) { break 'b99 13i64; } 0i64 }), E1::V1 { .. } => 4747727987833283788i64, E1::V2(..) => -8542017550251043981i64, E1::V0(..) => (-((-8013264163515475113i64 >> (0b10001011100110100011110110000101111011000111101011100001000011i64 & 63)) >> 1)), E1::V3 => (!8_205_907_837_242_552_038i64) })) } else { E0::V1(m1.0, (-((-({ let b100: i64 = -5i64; (b100 ^ 8695230414477643893i64) } >> 1)) >> 1))) });
            let mut v101: u16 = pick((r3 != Ok((if (((0x5u32 & 0x7fffffffu32) + (((2147483649u32 & 32767) * (3_102_767_224u32 & 0x7fffu32)) & 2147483647)) != 19) { Pair::new(u16::make(41823), C0[(v37 as usize) % 6]) } else { pick((true == false), Pair::new((if ((((57u64 & 9223372036854775807) + (10418670757240903131u64 & 9223372036854775807)) > u64::make(19104)) && (!(m1.0 > 1.5e-3f32))) { C0[(v37 as usize) % 6] } else { C0[1] }), ((((!pick(false, 3i16, 34i16)) as u16) | 32768u16) - (((m1.0 * pick::<f32>(false, m1.0, m1.0)) as u16) & 32767))), Pair::new(C0[(v37 as usize) % 6], 73u16)) }))), C0[(v37 as usize) % 6], (C0[(v37 as usize) % 6] >> (0x4067f68548c3b9fei64 & 15)));
        } else if matches!(m2, _ if (((('b102: { if (v37 > v37) { break 'b102 ((4758504086601039527u64 & 2_147_483_647u64) * (18446744073709551615u64 & 2147483647u64)); } u64::make(41092) }) >> ((90isize >> (-531_113_965i32 & 31)) & 63)) >> ((pick((false != false), C0[(v37 as usize) % 6], (C0[(v37 as usize) % 6] & C0[(v37 as usize) % 6])) | (64_875u16 / (C0[(v37 as usize) % 6] | 1))) & 63)) != 7105914182550134566)) {
            match m2 {
                E1::V2(p103) => {}
                E1::V2(p104) => {
                    if (((i8::make(60731) & 63) - (15i8 & 63)) == 73) {
                        let mut v106: u64 = div_u64(1141918763194848526u64, u64::make(5080));
                        let mut v107: f32 = ((m1.0 + ((pick::<usize>(true, 85usize, 2861754507usize) as f32) / pick(((3027483637usize / (1_468_394_082usize | 1)) < ((150_264_196usize | 2147483648) - (0b11101 & 2147483647))), (('b108: { if (18094i16 < -32767i16) { break 'b108 ((v37 & 7) * (v37 & 7)); } ((0xbau8 & 7) * (v37 & 7)) }) as f32), (((p104 & 1073741823) + (p104 & 0x3fffffff)) as f32)))) % (((((507_634_139isize ^ pick(true, -16isize, 24isize)) as f32) * (m1.0 as f32)) / ((('b109: { if (262377277u32 == 1) { break 'b109 pick(true, -73.929f32, -461845.9f32); } 201049.5581f32 }) % (5.71e-8 * (match v106 { p110 => m1.0 }))) * (if ((-(53i8 >> 1)) != 55) { m1.0 } else { m1.0 }))) / ((m1.0 / m1.0) - m1.0)));
                    } else if ((({ let b111: u64 = (13_012_361_836_703_132_776u64 | 0x47u64); (b111 ^ 536870912u64) } | 9223372036854775808u64) - (2_182_800_769_724_249_946u64 & 9223372036854775807)) > 16091546591554599226) {
                        println!("main | {:E} | {r3:?}", v37);
                        print!("main, {:?}\n", r15);
                    } else if (u32::MAX >= (391183620usize as u32)) {
                        let v112: (f32,) = (if (704852.2f64 >= ((574473.8397 / 41.59) / 79.222)) { ((if (match r10 { Ok(_) => true, _ => false }) { pick(((0x59u32 % (93u32 | 1)) < 1011340132), (m1.0 / pick(true, -45.73f32, 69.800f32)), -55.473f32) } else { (-25759i16 as f32) }),) } else { (m1.0,) });
                        match &C0 {
                            [.., p113] => {
                                let &v115: &Pair<i64> = &Pair { a: -3641138995885757364i64, b: -188_790_933_838_134_983i64 };
                            }
                            _ => {
                                let v116: (Result<usize, E1>, K0) = (Err((match r14 { None => r16, None if (((((3323392696u32 / (94u32 | 1)) & 32_767u32) * (((if false { 0x0u32 } else { 3824227376u32 }) % (u32::make(20057) | 1)) & 32767)) != 82) != (matches!(r15, None if (!(r14 == r14))) == (v37 < v37))) => E1::V4, Some((5972376029834915307..5972376029834915339, 2u16 | 44 | 62 | 64443)) => r16, w117 => r16 })), K0::V0);
                            }
                        }
                    }
                    let v118: i16 = ((((-(16_411 >> 1)) & 127) * ((29_831 & pick(('\'' >= '\u{10ffff}'), 16_039i16, -16i16)) & 127)) ^ pick::<i16>(false, i16::make(91465), (pick::<i16>(((76.478f32 <= m1.0) >= (-128i8 <= 84)), -9905i16, (0x3bi16 ^ pick::<i16>(true, 24i16, 0b111111111111111i16))) << (56i8 & 15))) ^ ((pick((!(r11 != pick::<(Option<u16>,)>(true, r11, r12))), (if false { ((-7i16 & 127) * (0b11111i16 & 127)) } else { (!(!-1769i16)) }), { let b119: i16 = -32767i16; (b119 ^ i16::make(36228)) }) & 0b11111111111111) - (((64 & 16383) + ((((-(98 >> 1)) << (p104 & 15)) ^ ((79 & 16383) - (22613 & 16383))) & 16_383)) & 16383i16)) ^ 2 ^ 81 ^ (if (0x44i32 > p104) { 0x9f2i16 } else { 29239i16 }) ^ ((i16::make(83422) & 127) * (pick((82u32 >= 55), ((-20802i16 & 127) * (0b100011000001010i16 & 127)), i16::make(54893)) & 127)) ^ { let b120: i16 = ((61i16 & 16383) + ((0x4ci16 >> (262_145u32 & 15)) & 16383)); (b120 ^ i16::make(35620)) });
                }
                E1::V3 => {
                    if ((false == (41i16 >= -17201)) ^ (((((524_287usize % (1_283_019_176usize | 1)) | (((pick::<usize>(false, 4_294_967_294usize, 19usize) & 2147483647) + ((1506400492usize ^ 0x41996220usize) & 2147483647)) >> ({ let b121: u32 = 1678492841u32; (b121 ^ 27u32) } & 31))) & 32767) * ((2_067_074_924usize ^ 1152186937usize) & 32767)) < (((if ((4979i16 != i16::MIN) ^ (4i64 == -8599888749449713082i64)) { C0.len() } else { (pick::<usize>(true, 0x4usize, 9usize) | 4064330382usize) }) ^ (4_262_200_796usize ^ 4011848614)) & 61))) {
                        let mut v122: i32 = ((0i32 & (-1i32 & (pick((9557626025081304351u64 < 12100344777603113099), (((0i32 & 1_073_741_823) - (-1969205575i32 & 1073741823)) & 1607100511i32), ('b123: { if (true || false) { break 'b123 54i32; } -891670513i32 })) >> ((68i64 & -9_071_386_147_108_963_673i64) & 31)))) & 512i32);
                        let v124: f64 = (if (!(matches!(r10, Ok(Pair { a: 12 | 63 | 0xff | 513, b: 0..1u16 }) if (match r16 { E1::V2(_) => true, _ => false })) == (r3 == pick(matches!(m2, E1::V3), r3, Err("\u{1F600}!"))))) { -849633.7021f64 } else { (((-85.905f64 as f64) + -295875.52f64) + 245297.9774f64 + (match r10 { Err(p126) => ((v37 as f64) + (-7.6e-184f64)), Err("hello") => 28.112f64, Err("x y z") => (match v37 { _ => -875495.5078f64 }), Ok(_) => -31.698f64, w127 => 88.610f64 }) + (pick(((--94.950f64) > -30.571), -738485733isize, 513isize) as f64) + 65536.0f64 + 4.252f64 + (-(match r3 { Ok(Pair { a: 8193 | 33626u16, b: p128 }) => 1.75e57f64, Ok(Pair { a: _, b: 50659 }) => -28.443f64, Err(p129) => 7.54e175f64, Ok(Pair { a: 15..47, b: p130 }) if ((match v37 { p131 @ 27..=140u8 => m1.0, 48..0x5c => (match p130 { 54 => -48.956f32, w133 => m1.0 }), 138..185 => m1.0, 0u8..50 => (m1.0 as f32), 0..1u8 => 580978.8072f32, _ => (if (0x4c5d185u32 > 0x0) { (match v37 { 106u8..=113 if (50.791f64 >= (if ((-258977749i32 != v122) != (r3 != r10)) { (match r10 { Err("quote\"q") => (257997.7117f64 * 77.208f64), Ok(_) => 9.82e152f64, w134 => (49303u16 as f64) }) } else { pick((both(&v37, &v122) < ((9223372036854775806 & 4611686018427387903) - (-11 & 4_611_686_018_427_387_903i64))), 5.552f64, -39.743f64) })) => m1.0, _ => m1.0 }) } else { m1.0 }) }) == m1.0) => -755035.657303f64, _ => (v122 as f64) })) + 673269.625f64 + 66.240f64 + -641861.21f64) });
                    }
                    for i137 in -119i8..=-118 {
                        let v138: isize = (((((match r15 { None => 33554432isize, None => (83isize & ((isize::make(17921) & 1073741823) - (add_isize(24isize, -1086771036isize) & 1_073_741_823))), _ => sub_isize((((i137 & 63) + (25i8 & 63)) as isize), -457972087isize) }) & 1_073_741_823) + (-1558114827 & 1073741823)) & 32767) * (1 & 32767));
                        let v140: Result<K0, E1> = Err(r16);
                        match C0 {
                            [p141, _, _, p142, _, _] => {
                                match C0 {
                                    [_, 1, p143, p144, ..] => {
                                        let mut v152: i16 = (18260 ^ 30 ^ 4095i16 ^ div_i16(34i16, ((if (r15 == None) { 18_423i16 } else { -11i16 }) / ((0b10011000001110i16 & 16383) + 1))) ^ (((-4 & ((-4144 & 16383) + (i16::make(92286) & 16_383))) & -1) / ((-1 & 16_383i16) + 1)) ^ -15_947 ^ ((0x2f & 16383) + (6639 & 16383)) ^ -7 ^ (('9' as i16) % (((-(((0x63 & 16383i16) + (-734i16 & 16383)) >> 1)) & 16383) + 1)) ^ -1);
                                    }
                                    [_, .., p145, p146] => {
                                    }
                                    [_, _, p147, p148, _, _] => {
                                    }
                                    [0x200, p149, p150, p151, 0xd0d6..53497u16, _] => {
                                        if (i8::make(38942) >= pick::<i8>((-1_129_864_986i32 == ((2097152 & 0x3fffffffi32) + ((((536870913 >> (0x1u64 & 31)) & 0x3fffffffi32) + (1 & 1073741823i32)) & 1073741823))), (!(i137 * (i137 & i8::make(50410)))), ((-1e-7f64) as i8))) {
                                            let v163: S0 = (if (((r15 != None) || (v37 > v37)) == (m1.0 > (m1.0 + pick((r14 == r15), m1.0, m1.0)))) { S0 { f0: 8.78e199, f1: pick((m1.0 < ((m1.0 + -45.796f32) - m1.0)), (pick((match v140 { Ok(K0::V0) => true, _ => false }), (!false), true) <= pick((!true), pick::<bool>(false, true, false), true)), false) } } else { S0 { f0: (((if (false != false) { -84.45f64 } else { 2.948f64 }) / (((v37 | 128) - (128u8 & 127)) as f64)) / 702934.03), f1: (181970628usize <= (30i64 as usize)) } });
                                        }
                                    }
                                    _ => {
                                        let v164: u16 = u16::make(99583);
                                        let v165: Result<S1, &'static str> = (match r10 { Ok(Pair { a: p166, b: _ }) if false => (if (-16679i16 != { let b169: i16 = (0b110000000111i16 & ((127i16 & 127) * (-29_719i16 & 127))); (b169 ^ (if (!true) { sub_i16(-32_767i16, -1i16) } else { 23i16 })) }) { Err("0123456789") } else { (if ((true > false) > true) { Err("line\nbreak") } else { Ok(pick((i16::make(51256) > 36i16), (match v138 { -2_147_483_648isize..-668_011_870 => S1(pick::<S0>(true, S0 { f0: -841111.65, f1: false }, S0 { f0: pick(false, -283307.917f64, (match r12 { (Some(57914),) if (((m1.0 + pick((true | true), (m1.0 / m1.0), pick::<f32>(false, m1.0, 35.737f32))) + m1.0) > ((535532.82f32 / m1.0) * pick((0x3eusize != 3559455692), (pick(true, i137, i137) as f32), ('b172: { if (1780000107i32 < i32::MIN) { break 'b172 (m1.0 + 0.5f32); } m1.0 })))) => -57639.176427f64, (Some(0 | 25 | 51073 | 65535),) => 371590.0f64, (None,) => 25.306f64, w173 => (match v140 { _ if (u64::make(91492) < ('\u{10ffff}' as u64)) => 1e-7f64, Err(E1::V2(-1697431227i32)) => -79.917f64, _ => 47.703f64 }) })), f1: false }), ('b175: { if (true <= ((2450i16 < 29225) || (match r16 { E1::V2(_) => true, _ => false }))) { break 'b175 S0 { f0: (if (('b176: { if (24i32 > -817_230_486) { break 'b176 v37; } sub_u8(v37, v37) }) >= (188 % (v37 | 1))) { (30.633f64 * ((v37 & 0x60u8) as f64)) } else { 65536.0f64 }), f1: false }; } pick::<S0>(((27i8 ^ i137) == i137), S0 { f0: -441548.62291, f1: false }, S0 { f0: 50.300, f1: ((503988336u32 <= 766703791) != (pick::<i8>((true | true), -2i8, i137) == i8::make(26355))) }) })), 1771435498 => S1(S0 { f0: (42487u16 as f64), f1: true }, S0 { f0: ((pick::<f64>((37u32 >= 49), 1.90e-45f64, -86.164f64) * -74.606) % ('b177: { if true { break 'b177 ((5.61e-182f64 / 813759.34f64) + -10.967f64); } 51.827f64 })), f1: (135897991i32 >= (pick((-18i64 > 3_144_504_794_039_141_428), ((0x2ai32 & 1073741823) + (-11i32 & 1073741823)), 1i32) & 82)) }), -678185996isize..=13 => pick(true, S1(S0 { f0: pick::<f64>((r10 != ('b178: { if (9.79e111f64 < 992879.24) { break 'b178 r3; } r3 })), 44162.044976f64, -97.796f64), f1: false }, S0 { f0: pick((56i32 >= -1_626_348_061), ((24.379f64 - -82.508f64) / 1.19e75f64), (-25984i16 as f64)), f1: true }), S1(('b179: { if false { break 'b179 S0 { f0: 6.849, f1: (49i8 >= (-(i137 >> 1))) }; } S0 { f0: ('b180: { if (3388093665usize > 65) { break 'b180 -410520.0f64; } (((v138 & 32767) * (33isize & 32767)) as f64) }), f1: (matches!(v140, _) | (v138 == ((v138 % ((v138 & 1073741823) + 1)) | v138))) } }), pick::<S0>((({ let b181: u8 = v37; (b181 ^ v37) } < 3u8) != (95usize >= 601435119)), ('b182: { if (matches!(v37, 13..40) && (0x0usize != 59usize)) { break 'b182 S0 { f0: 6.921, f1: true }; } S0 { f0: (m1.0 as f64), f1: (u64::make(37666) <= u64::make(60780)) } }), S0 { f0: ((pick((89u64 <= 0x48cab5747c5c6590), (if false { -750353.8771f64 } else { 37.868f64 }), -43.78f64) - (match r11 { p183 if (87usize > ((if (80i32 < -1547924468) { 1_441_597_563usize } else { pick::<usize>(true, 58usize, 2097151usize) }) & ((usize::make(78628) ^ 60) ^ C0.len()))) => -65.454f64, (None,) => -23.892f64, (Some(p184),) => 839015.468f64, (Some(92),) if ((((match i137 { 38 if ((if (-2i32 < pick::<i32>((false != false), 0x7fffffffi32, 0b1111111111111111111111111111111i32)) { ((p142.val() & 2147483647) * (build::<i64>(16) & 2147483647)) } else { (i137 as i64) }) <= ((((match p142 { 63 | 29377 => -17i64, _ => 71i64 }) << (p142 & 63)) & 4611686018427387903) + ({ let b186: i64 = -19i64; (b186 ^ 9_223_372_036_854_775_806i64) } & 4611686018427387903))) => 23u32, -100 => 82u32, i8::MIN..61 => 0x5eu32, -44 => 395_321_318u32, w187 => 2947783657u32 }) >= 1) == (-98.940f64 > 19.996)) & ((65i32 <= 35) && (4566755127254943459u64 <= (-117065.25f32 as u64)))) => -645819.5f64, w188 => -83.9f64 })) % (-2.5e3 + pick((42usize < 24), pick::<f64>(false, 299693.3f64, -976515.956f64), 68.7f64))), f1: ((pick((58u32 == 4_294_967_295), false, false) as u64) < ((0 << (div_u8(v37, v37) & 63)) >> ((81i64 | -2930211457016038510i64) & 63))) }))), -2_147_483_648..-354003309 if (0b10111110000000000100000101101111u32 >= (3712034076 ^ ((m1.0 - m1.0) as u32))) => S1(S0 { f0: (match r12 { (Some(23565u16..=61872),) => (--211274.7f64), (p189,) => pick::<f64>((v37 > v37), 98.200f64, -100.128f64) }), f1: true }, S0 { f0: (pick(matches!(p142, 0..51 if (!((1219u16 % p166) != 86))), (0.0f64 * -89.239f64), ((6.84e-144f64 * 0.5f64) + 968437.87363f64)) * 798598.662), f1: false }), p170 @ 32..=2086259795 => pick(false, S1(S0 { f0: (61.115 + (3.14159 * (75.550 % -33.941))), f1: true }, S0 { f0: 2.77, f1: pick::<bool>((('b190: { if (true ^ false) { break 'b190 ((0xdc7616du32 & 32767) * (0x52u32 & 32_767)); } ((0x7f4b2d7au32 | 2147483648) - (1_792_540_394u32 & 2_147_483_647)) }) > pick(false, mul_u32(88u32, 10u32), 4_267_931_321u32)), ((295184055u32 >> (div_u64(34359738368u64, 12_599_477_125_554_888_723u64) & 31)) <= ('b191: { if (p166 >= p166) { break 'b191 127u32; } 123257686u32 })), (i137 > i137)) }), S1(S0 { f0: (-303514.6 % (((771078.01 % 86.105) - (55.546 / 871334.0357)) - -20.594)), f1: true }, S0 { f0: (-pick((p170 < 84), (8.257f64 + (144115188075855872i64 as f64)), 0.0f64)), f1: false })), _ => S1((match i137 { 59 | 77 if (8448171192326789757u64 > 4611686018427387905) => S0 { f0: 1.51e17, f1: (pick(((true || true) == false), 1_009_835_728usize, 4020463423usize) > (837851871 ^ (2_097_153 % (72 | 1)))) }, p192 @ -17..=10 if (match r14 { Some(_) => true, _ => false }) => S0 { f0: ((99.151 - -225932.6) - ((-pick(true, -20.834f64, -47.658f64)) * (match r15 { Some((0xe2c6a697e45aba5f, _)) => 458678.24412f64, None => 90.937f64, _ => 23.834f64 }))), f1: (!(((p142 as f64) <= (match p166 { 17 | 30 | 75 => -220101.72f64, 2 => 2.681f64, w194 => 1e-7f64 })) & (49i32 == 512))) }, p193 => S0 { f0: (match r10 { Err(_) => 2.4e27f64, Err(p195) => -68.431f64, Err(p196) => ('b199: { if (36usize == 91) { break 'b199 16777217.0f64; } 66.468f64 }), _ if (pick((1023u32 >= 0), m1.0, m1.0) < m1.0) => (if (true == true) { -94.951f64 } else { -375391.313384f64 }), Ok(p197) => 4.21e-195f64, w198 => 313531.5391f64 }), f1: (false == (pick::<i32>((v37 > 132), { let b200: i32 = 60i32; (b200 ^ 82i32) }, -84159464i32) >= ((-1158578668 & 32767) * (-354_742_887 & 0x7fff)))) } }), (match r12 { (_,) if (!((match r10 { _ if false => (-(258013586i32 >> 1)), Err(p201) => 2147483646i32, w202 => -1_100_859_873i32 }) < i32::make(76157))) => pick((false == true), pick(true, S0 { f0: ('b205: { if (match r15 { Some(_) => true, _ => false }) { break 'b205 (-38.3f64 * (1u8 as f64)); } 80.612f64 }), f1: ((sub_u8(v37, 0x50u8) % (v37 | 1)) >= ((v37 & 127) + (v37 & 127))) }, S0 { f0: -993435.0418, f1: ((true | ((true <= true) && true)) && matches!(r16, E1::V4 if (matches!(r15, Some((3967442306214712380u64..3_967_442_306_214_712_401u64, 0..6155))) & (false > true)))) }), pick(false, S0 { f0: (match r3 { Ok(Pair { a: 84u16, b: p206 }) => (-837237.7f64 * -53.630f64), Ok(Pair { a: p207 @ 0b1010111..=0xfffe, b: p208 }) => pick::<f64>((9usize != 245_113_613), 98.839f64, 890140.0f64), Ok(Pair { a: 58, b: p209 }) if (p166 != (p166 << (664058600i32 & 15))) => (--69.961f64), w210 => 6.16e-142f64 }), f1: pick((matches!(r16, E1::V0(..) if matches!(p141, 45..=30325)) && matches!(v37, 0x1u8..=u8::MAX)), false, ((0x4aai16 / ((-502i16 & 16_383) + 1)) < (0x4da4 / ((0b1011101 & 16383) + 1)))) }, S0 { f0: 65536.0, f1: true })), (None,) => S0 { f0: (((pick::<i32>((p141 != v164), pick::<i32>(false, 0x1ci32, 535432592i32), 262_143i32) & 0b111111111111111) * (((-14i32 << (v37 & 31)) / (((-1_792_553_412i32 & 83i32) & 1073741823) + 1)) & 32767)) as f64), f1: (matches!(i137, 43..0b1001111i8) & (0x81i32 != (pick::<i32>(false, 79i32, 2147483646i32) % ((((2147483647 & 1073741823) - (0x642c9366 & 1073741823)) & 1073741823) + 1)))) }, (p203,) if (((((1u64 < 97) ^ (true ^ false)) || (v138 < v138)) & (3885613430usize > 3_160_262_842)) == (i32::make(74925) == ('0' as i32))) => S0 { f0: 1.0, f1: (((63u32 | 2147483648) - (((3u32 << (98i64 & 31)) & (39u32 & 2841120614u32)) & 2147483647)) == 3_180_027_046) }, _ => S0 { f0: 204605.59008, f1: pick(false, false, false) } })) }), S1(S0 { f0: ((-163107.25) * 6.99e-49), f1: false }, S0 { f0: (73.606 + 91.453), f1: true }))) }) }), Ok(Pair { a: p167, b: 46 }) => Ok(S1(S0 { f0: 14.342, f1: pick((-102i8 >= ((if false { i137 } else { i137 }) | i137)), true, (56u32 == 1114536856u32)) }, pick((m1 == ('b213: { if (!true) { break 'b213 m1; } m1 })), S0 { f0: pick((((2466156739u32 ^ 2u32) ^ (613289397u32 % (0xf67f92ccu32 | 1))) == 29u32), (pick::<f64>((true != true), (-722736.0f64 / -55.508f64), 44.903f64) + (51892.38f64 % 57.989f64)), 350081.0f64), f1: pick(((-1_946_805_070i32 ^ 28i32) < ((2147483647 & 32767) * (pick(false, -1644904985i32, -1i32) & 32767))), false, (match v164 { 91 | 19_918 => true, _ => false })) }, S0 { f0: -98.451, f1: false }))), Ok(Pair { a: _, b: _ }) => pick::<Result<S1, &'static str>>(('\u{7f}' >= '_'), (if ((match v164 { 21..=62398u16 => -823802.09567f64, 0 => 4294967296.0f64, _ => 95.22f64 }) != 1.0) { pick::<Result<S1, &'static str>>(((2368857632u32 != 44) != (i64::MIN != 3_651_103_325_576_053_371)), ('b215: { if false { break 'b215 Err("back\\slash"); } Err("back\\slash") }), Ok((if (60_923_988i32 == -522323650) { S1(S0 { f0: 394656.7594, f1: (!(r12 != pick::<(Option<u16>,)>((m1.0 == m1.0), r12, (None,)))) }, S0 { f0: (((((v138 ^ v138) & 32767) * (v138 & 32767)) as f64) - ((-505399.3833 * 8.36e-44) % -82.434)), f1: true }) } else { S1(S0 { f0: ((-70.901 * pick((3135815635313660299u64 > 1_099_511_627_776), -2.5e3f64, 4.43e-98f64)) + 47.479), f1: true }, S0 { f0: (m1.0 as f64), f1: pick::<bool>((r3 == Ok(Pair::new(v164, ((pick((matches!(r16, E1::V1 { x0: _, x1: _ } if false) || (-2147483647isize >= v138)), first(&C0[..], ((C0[4] & 32_767) + (p142 & 32767))), (((p141 | 0b1000000000000000) - (60u16 & 32767)) % (74u16 | 1))) & 127) * (p141 & 127))))), false, false) }) }))) } else { Err("x y z") }), Err("")), Err("") => Ok(S1(S0 { f0: ('b217: { if (({ let b218: u16 = p142; (b218 ^ p142) } & C0[(v138 as usize) % 6]) >= ((if false { 16u16 } else { p142 }) >> (43u64 & 15))) { break 'b217 (-952185.35f64 * -55.864f64); } pick::<f64>((4_263_452_625u32 == pick::<u32>(false, 1638916906u32, 0x2u32)), ('b219: { if false { break 'b219 100.0f64; } -47.541f64 }), -87.932f64) }), f1: true }, S0 { f0: 2.2e-76, f1: false })), p168 => Ok(S1((if ((false != true) || (i137 <= i137)) { S0 { f0: (53.209 * ((68i32 as f64) * pick::<f64>(true, 58.463f64, pick(true, 2.11e-49f64, 83.0f64)))), f1: false } } else { S0 { f0: pick(false, 4.925f64, pick::<f64>(false, (-21.295f64 + pick(false, 65536.0f64, 16850.235147f64)), (4294967296.0f64 / -75201.466f64))), f1: ('\u{7f}' > '\\') } }), (match r15 { Some((1902432473327859403u64 | 12854389072853694026u64, _)) => S0 { f0: (-1.908), f1: matches!(p142, 71..=72u16) }, _ if (((0x877cu16 & 127) * (u16::make(4610) & 127)) >= ((first(&C0[..], C0[(v138 as usize) % 6]) ^ C0[4]) << ((match i137 { 71 if (p168 != r10) => -14i16, _ => -15_701i16 }) & 15))) => pick::<S0>((false == true), S0 { f0: (pick::<f64>((!(0x4au16 < p141)), ((4.60e-63f64 * -1.0f64) + (13u64 as f64)), (-76.271f64 - 40238.637049f64)) + (1e10f64 as f64)), f1: false }, S0 { f0: 6.41e-94, f1: false }), Some((_, p221)) if false => (match r10 { Err("hello") => S0 { f0: (match r14 { None => 5.56e-72f64, w224 => ('b225: { if (false ^ true) { break 'b225 59.978f64; } -95.371f64 }) }), f1: ((1_171_076_657u32 == 47) || ((i137 ^ i137) > (20 & i8::make(17557)))) }, Err("line\nbreak") => S0 { f0: -728082.66, f1: false }, w223 => S0 { f0: pick(('\u{10ffff}' == '\\'), (--152346.2f64), ((-752879.581f64) / -821012.059086f64)), f1: false } }), Some((_, 51652..51697)) => S0 { f0: pick::<f64>((('b226: { if (71.578f64 != 57.590) { break 'b226 i32::make(23447); } 524_287i32 }) > 0b1001001000010111000111010110111), -59.780f64, 49.186f64), f1: false }, Some(_) => S0 { f0: ((match p168 { Ok(Pair { a: 2 | 29146 | 43050, b: _ }) if (((match r14 { Some((5 | 26u64 | 72 | u64::MAX, 5..=51)) => -362_369_393i32, Some((p227 @ 18..=5821599915674606864, 11828)) => -11i32, p228 if (('b229: { if (!(i8::make(86059) <= i137)) { break 'b229 false; } false }) < pick::<bool>((match p141 { 16_349..16383 => true, _ => false }), true, false)) => (129i32 & -7i32), Some((p230, p231 @ 0b1110100001000u16..=20_691)) => -11i32, Some((_, 40943..40948)) if (m1.0 > (((69u8 | 128) - (u8::make(52639) & 127)) as f32)) => add_i32(45i32, 81i32), _ => (match m2 { E1::V1 { x0: _, x1: _ } => -2147483647i32, E1::V3 => 0x6i32, E1::V0(_, p233) => p233, E1::V2(_) => 1579702744i32, E1::V4 => 2147483646i32 }) }) | ('b234: { if (0x684e67e6i32 == (26 % ((-367568200 & 0b111111111111111111111111111111) + 1))) { break 'b234 ((pick::<i32>(true, -388475443i32, 283879971i32) & 1073741823) + (536870913i32 & 0b111111111111111111111111111111i32)); } (((m1.0 as i32) & 1073741823) - (8192i32 & 1073741823)) })) == (('b235: { if ((11i32 / ((1651137256i32 & 1073741823) + 1)) > 128) { break 'b235 -70491815i32; } -10i32 }) | ((i32::make(22701) << (v138 & 31)) | 78))) => pick(true, 88.890f64, 58.472f64), Ok(Pair { a: _, b: 0b1000101 }) => 742596.0f64, _ => 46.145f64 }) + pick((m1.0 >= pick::<f32>(false, m1.0, m1.0)), 45.892f64, 56.525f64)), f1: (match p141 { 3 | 6 | 24 => true, _ => false }) }, w222 => S0 { f0: pick::<f64>((28u32 >= 24), -26.96f64, (pick((2290529666159593604i64 == 6_772_331_155_547_194_187), 0u64, (2097153u64 & 5u64)) as f64)), f1: (pick::<f32>((0u64 != 4564410319311823706), (isize::make(48187) as f32), -439364.0f32) < m1.0) } }))) });
                                    }
                                }
                            }
                            _ => {
                                let mut v237: isize = v138;
                            }
                        }
                    }
                }
                E1::V2(_) => {
                    if (18u64 == u64::make(31677)) {
                        let v238: bool = false;
                    } else {
                        println!("main {:?}", m2);
                        let mut v239: Option<Result<u32, u8>> = Some((match r15 { Some(_) => (if (false || true) { (if false { Ok(pick::<u32>((r3 == Err((if (match v37 { 64 => true, _ => false }) { ('b241: { if ((r10 != r3) || ('\\' != '\u{ff}')) { break 'b241 "ABCdef"; } "line\nbreak" }) } else { "line\nbreak" }))), 1661357923u32, (99u32 ^ { let b242: u32 = 804530951u32; (b242 ^ ((0b1000000011010000110011000100000u32 & 2147483647) + (u32::MAX & 2147483647))) }))) } else { Err(v37) }) } else { Ok((((pick::<u32>((match r10 { Ok(Pair { a: _, b: _ }) => true, _ => false }), 1073741825u32, 93u32) << (34i32 & 31)) | 2147483648) - ((3403152289u32 | 69u32) & 2147483647))) }), None => Err(v37), Some((77, _)) => Err(100u8), Some((91, 83u16)) if (C0 == pick::<[u16; 6]>(true, C0, C0)) => (if (3979481537usize != 4_169_250_043) { pick(false, Ok((((if (match r10 { Ok(Pair { a: _, b: 7 | 92u16 }) => true, _ => false }) { 3977316005u32 } else { 66u32 }) & 2147483647) + ({ let b243: u32 = ((1_618_761_396u32 & 151545212u32) ^ (1u32 % (8u32 | 1))); (b243 ^ ((17u32 & 0b1100010u32) % (99u32 | 1))) } & 2147483647))), Err(94u8)) } else { Ok(1u32) }), _ => Err(v37) }));
                    }
                }
                _ => {
                    for i244 in 0u64..4 {
                        let mut v245: u64 = 100u64;
                        if (((-1167i16 | 0x4i16) >= (-11282i16 % ((0x2107i16 & 16383) + 1))) == ((((i244 >> (7224662912312649039i64 & 63)) <= (true as u64)) || matches!(r3, _)) <= ('b246: { if (!(('\0' == '\0') != (0b1usize != 52))) { break 'b246 (m1 != pick((-73.862f64 > -870077.125), S2((m1.0 + m1.0)), m1)); } ((add_isize(1102348004isize, -1552097310isize) % (((26usize as isize) & 1073741823) + 1)) == -14) }))) {
                            break;
                        }
                        if (u32::make(39806) >= ((('b247: { if (42u8 != v37) { break 'b247 3116336470u32; } 2035526104u32 }) & 48) % (5 | 1))) {
                            break;
                        }
                        let mut v248: i64 = (match v245 { 1207729271151392589..1207729271151392621 => 16i64, 64..=13528959987191240559 => 32_767i64, 8 | 8290011650499559830 => 0i64, 0..0xd => 0x21i64, 17272249780498519516 => -1i64, w249 => (v37 as i64) });
                    }
                }
            }
        } else {
            let v250: i32 = pick((70i16 < mul_i16(('b251: { if ((pick(false, true, false) == true) || (C0[0] != C0[5])) { break 'b251 -23078i16; } 32766i16 }), -9i16)), i32::make(12756), 1_425_753_141i32);
            let S0 { f0: v254, f1: v255 }: S0 = (if (!(41u32 == (0xef2e2c6a / ((49u32 << ((true as usize) & 31)) | 1)))) { S0 { f0: (344692.7 + 2.0), f1: false } } else { S0 { f0: pick::<f64>((m1.0 > m1.0), 54.587f64, ('b253: { if ((m1.0 == m1.0) == (277393288isize < 66)) { break 'b253 (-(-49.159f64 + -771023.256f64)); } 31.150f64 })), f1: (!true) } });
        }
    } else if (2u32 >= 1554974581u32) {
    } else if ((!(!matches!(r10, Ok(Pair { a: 0x0..1u16, b: _ })))) | (36i8 > -124)) {
    }
    let v256: i16 = (17 ^ 16322 ^ 0b10111010111000 ^ (0b1001001 ^ ((((('b257: { if (!true) { break 'b257 (70i16 << (13337i16 & 15)); } ((12568i16 & 16383) + (0x1i16 & 16383)) }) & 16383) + (-14i16 & 16383)) & 127) * (-20592 & 127))) ^ 12 ^ 20 ^ ('b258: { if ((r10 != (if (r11 == r11) { r3 } else { r3 })) && (!(r16 != m2))) { break 'b258 ('b259: { if false { break 'b259 -32767i16; } (match r16 { E1::V3 => ((94i16 & 16_383) + (-130i16 & 16383)), E1::V2(268435455) => 17i16, E1::V3 => 27453i16, w260 => -1i16 }) }); } 1i16 }) ^ (1i8 as i16));
    fn l261(x0: u64, x1: bool, x2: u32) -> f32 {
        685477.32f32
    }
    let mut v262: i64 = -1;
    let mut v263: u32 = 2_700_794_629;
    match r10 {
        Err(p264) => {}
        Ok(Pair { a: p265 @ 69u16..=0b1100000011011010u16, b: _ }) if ((!(!((v256 == v256) | (!true)))) | ((r12 != ((if ((pick::<usize>(true, 34usize, usize::MAX) & 0b1010010usize) >= 1073741825) { r12.0 } else { r11.0 }),)) != (r14 != r15))) => {}
        Ok(Pair { a: p266, b: _ }) => {}
        Ok(_) => {}
        w267 => {}
    }
}
