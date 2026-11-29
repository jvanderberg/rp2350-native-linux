// fuzz seed 721793 hazard 0.0
#[derive(Clone, Copy, Debug, PartialEq)]
struct S0 {
    f0: i16,
    f1: i32,
    f2: i32,
    f3: [usize; 1],
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct S1(i32, Pair<u64>, i8, u16, i32);

#[derive(Clone, Copy, Debug, PartialEq)]
struct S2 {
    f0: (u64,),
    f1: &'static str,
    f2: Option<i64>,
    f3: Result<i64, &'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct S3(&'static str);

#[derive(Clone, Copy, Debug, PartialEq)]
enum E0 {
    V0,
    V1,
    V2 { x0: u32, x1: u32 },
    V3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum E1 {
    V0,
    V1 { x0: u64 },
    V2,
    V3(char),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum K0 {
    V0,
    V1 = 104,
    V2,
    V3 = 709,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum K1 {
    V0,
    V1 = 344,
    V2 = 1235,
    V3,
}

struct D0 {
    id: u32,
    v: u32,
}

impl Drop for D0 {
    fn drop(&mut self) {
        println!("drop D0 {} {}", self.id, self.v);
    }
}

struct D1 {
    id: u32,
    v: u32,
}

impl Drop for D1 {
    fn drop(&mut self) {
        println!("drop D1 {} {}", self.id, self.v);
    }
}

struct H0 {
    g0: Option<D1>,
    g1: i64,
}

struct H1 {
    g0: Option<D1>,
    g1: Pair<i64>,
    g2: u8,
}

impl Drop for H1 {
    fn drop(&mut self) {
        println!("drop H1 {}", self.g2);
    }
}

enum M0 {
    A(D1),
    B(u32),
    C,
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
        self.f0.val() + self.f1.val() + self.f2.val()
    }
}

impl Val for S1 {
    fn val(&self) -> i64 {
        self.0.val() + self.1.val() + self.2.val() + self.3.val() + self.4.val()
    }
}

fn add_i16(a: i16, b: i16) -> i16 {
    if (b > 0 && a > i16::MAX - b) || (b < 0 && a < i16::MIN - b) { a } else { a + b }
}

fn add_i32(a: i32, b: i32) -> i32 {
    if (b > 0 && a > i32::MAX - b) || (b < 0 && a < i32::MIN - b) { a } else { a + b }
}

fn add_i64(a: i64, b: i64) -> i64 {
    if (b > 0 && a > i64::MAX - b) || (b < 0 && a < i64::MIN - b) { a } else { a + b }
}

fn add_u32(a: u32, b: u32) -> u32 {
    if a > u32::MAX - b { a } else { a + b }
}

fn add_usize(a: usize, b: usize) -> usize {
    if a > usize::MAX - b { a } else { a + b }
}

fn div_i16(a: i16, b: i16) -> i16 {
    if b == 0 || (a == i16::MIN && b == -1) { a } else { a / b }
}

fn div_i8(a: i8, b: i8) -> i8 {
    if b == 0 || (a == i8::MIN && b == -1) { a } else { a / b }
}

fn div_u64(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { a / b }
}

fn mul_i32(a: i32, b: i32) -> i32 {
    let p = a as i64 * b as i64;
    if p > i32::MAX as i64 || p < i32::MIN as i64 { a } else { a * b }
}

fn mul_i64(a: i64, b: i64) -> i64 {
    if a > -2147483648 && a < 2147483648 && b > -2147483648 && b < 2147483648 { a * b } else { a ^ b }
}

fn mul_u32(a: u32, b: u32) -> u32 {
    let p = a as u64 * b as u64;
    if p > u32::MAX as u64 || p < u32::MIN as u64 { a } else { a * b }
}

fn mul_u64(a: u64, b: u64) -> u64 {
    if a < 4294967296 && b < 4294967296 { a * b } else { a ^ b }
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

fn sub_u16(a: u16, b: u16) -> u16 {
    if a < b { b - a } else { a - b }
}

fn sub_u32(a: u32, b: u32) -> u32 {
    if a < b { b - a } else { a - b }
}

fn f1(a0: &[i32], a1: &mut [u32], a2: D0, a3: (i64,), mut a4: i32) -> Result<u32, u8> {
    println!("f1{}{:#?}{:?}{:?}", a4, a1, a3, a3);
    for i1 in 0x13u64..0x18u64 {
        let mut k2: u32 = 0;
        let v3: f32 = loop {
            k2 += 1;
            if k2 > 6 {
                break pick::<f32>((a3 == a3), 544660.4636f32, -22.495f32);
            }
            let v4: [i8; 3] = [((5i8 & 63) - (1i8 & 63)), sub_i8(-90i8, 63i8), 0x2ei8];
            let mut v5: bool = pick(((64u16 & (77u16 | 55_907u16)) == (65534 % (((14 | 32768) - (9 & 0b111111111111111)) | 1))), ((!(v4[(k2 as usize) % 3] > v4[1])) ^ (a3.0 == a4.twice())), true);
            let mut v6: i32 = (((-(first(a0, a0[(a4 as usize) % a0.len()]) >> 1)) & 1073741823) + (a4 & 1073741823));
        };
        let mut v7: f32 = ((v3 * (match a4 { -781987740 | 2_097_153 => v3, _ => v3 })) / ((-92.733f32 + v3) * ('b9: { if (true && false) { break 'b9 (a3.0 as f32); } 941006.136782f32 })));
    }
    let mut v10: i32 = i32::make(a1[(a4 as usize) % a1.len()]);
    drop(a2);
    (match v10 { -1684868172 | 2i32 | 2097153 | 2147483646 => Ok((if false { 29u32 } else { a1[(v10 as usize) % a1.len()] })), 8192i32..=0x1000000 => Err(125u8), 50..=80 if (a3 == (match a4 { _ if ((57u8 % (91u8 | 1)) == 192) => a3, 0x11i32 => a3, -2_147_483_648 => a3, -499_180_067 if true => a3, p11 => a3 })) => Err((0u8 ^ 88u8)), -18 | 1i32 | 67i32 | 483172352i32 => Err(44u8), p12 @ 14i32..=27 if (match v10 { 30..75 => true, _ => false }) => Ok({ let b14: u32 = a1[(a4 as usize) % a1.len()]; (b14 ^ a1[(v10 as usize) % a1.len()]) }), w13 => Ok((a1[(a4 as usize) % a1.len()] ^ a1[(w13 as usize) % a1.len()])) })
}

fn f2(a0: &H1, a1: &mut S1, a2: Option<Option<f32>>, a3: D0) -> Option<D1> {
    let v1: i64 = add_i64((match a2 { Some(Some(p2)) => a0.g1.a, Some(Some(_)) => ((17i64 & 4611686018427387903) + (-1i64 & 4611686018427387903)), w3 => 60i64 }), (match a2 { Some(None) => (a0.g1.a % (((*a0).g1.a & 4611686018427387903) + 1)), Some(None) => a0.g1.a, w4 => a0.g1.a }));
    print!("f2 {:?} {:?} {:05}\n", a2, a1, v1);
    let mut v1: u16 = (a1.3 | a1.3);
    a1.4 = (a0.g2 as i32);
    let None = a2 else { return Some(D1 { id: 2, v: (4294967294 | a3.id) }); };
    None
}

fn f3(a0: Pair<S2>) -> [i32; 2] {
    let mut v1: i16 = (if true { ((-16_038i16 | -32767i16) << (73i16 & 15)) } else { i16::make(5580) });
    let v2: H0 = H0 { g0: Some(D1 { id: 3, v: 1540668377 }), g1: i64::make(76625) };
    fn l3(x0: f64, x1: i16, x2: u8) -> u64 {
        ((((((match x1 { 15_226 if true => 1u64, _ => 44u64 }) >> (((202021351i32 & 32767) * (2147483647i32 & 32767)) & 63)) & 2147483647) * ((10992577683841986558 | 42) & 2147483647)) & 2147483647) * ((((36 & 0b1111111111111111111111111111111) * (83 & 2147483647u64)) / ((div_u64(0x1ffu64, 0x13acb92e0ec97b28u64) / (86 | 1)) | 1)) & 2147483647))
    }
    let ((mut v5, v6), v7): ((usize, i32), i32) = ((((500673806usize & 2147483647) + (1743661201usize & 2147483647)), 1i32), -619_142_086i32);
    'l9: for i8 in 15i32..0b10001i32 {
        let mut v10: i16 = (i16::make(50540) / ((v1 & 16383) + 1));
        let mut o11: Option<u32> = Some(2);
        while let Some(n12) = o11 {
            o11 = if n12 == 0 { None } else { Some(n12 - 1) };
            let mut v13: i8 = { let b14: i8 = 20i8; (b14 ^ ((93i8 & 63) + ((45i8 << ((91u8 as i32) & 7)) & 63))) };
            for i15 in 18usize..=21 {
                let mut v16: S1 = S1(v6, Pair { a: a0.b.f0.0, b: a0.a.f0.0 }, v13, 12533, v7);
                let mut v17: i64 = 90;
            }
            let S1(_, Pair { a: mut v20, b: mut v21 }, v22, v23, v24): S1 = S1(i8, Pair { a: a0.a.f0.0, b: a0.a.f0.0 }, 28, (v13 as u16), { let b19: i32 = i8; (b19 ^ i8) });
        }
    }
    print!("f3{:>1$}\n", v6, 7usize);
    'l26: for i25 in 8u64..=8 {
        v1 = add_i16(v1, pick::<i16>(((-2i8 != -59) == true), ((-27812i16 & 0b11111111111111i16) - ((v1 / ((v1 & 16383) + 1)) & 16383)), (v1 / ((((v1 & 16383) + (v1 & 16383)) & 16383i16) + 1))));
        if (v1 != (match i25 { 13074621933342634530..13074621933342634559u64 if (v5 != pick(true, v5, v5)) => v1, 66 => (-(v1 >> 1)), 64..=2004642333481449420 if (((146u8 & 127) + (0xf3u8 & 127)) != 0x4) => (-(v1 >> 1)), w27 => (match i25 { 83 => v1, p28 @ 2..=6876523804207772252 => 0b10010011101011i16, 6 | 10 => 17i16, 4_706_876_916_968_889_684 => 32_158i16, w29 => v1 }) })) {
            v1 &= (((((v1 & 16383) - (v1 & 16383)) | 1) & 16383) + ((((!v1) & 127) * ((v1 | i16::MAX) & 127i16)) & 16383));
        } else {
            let v30 = S3(pick::<&'static str>(true, a0.b.f1, a0.b.f1));
            match v1 {
                p31 => {
                    let v32: S3 = pick(((55.783f64 as u32) != { let b33: u32 = u32::make(14951); (b33 ^ 1631475132u32) }), S3(""), (if (false <= true) { v30 } else { S3(v30.0) }));
                }
            }
        }
    }
    let mut v34: usize = usize::make(15777);
    if true {
        let mut v35: E0 = (if ((a0.a.f0.0 << (35u8 & 63)) > a0.b.f0.0) { E0::V1 } else { E0::V3 });
        let v36: u16 = sub_u16(16_385u16, (match v5 { 1340077843 if (79u8 >= 154) => ((39u16 & 32767u16) + (60u16 & 32_767u16)), _ => 61917u16 }));
    } else {
        'l39: for i38 in 8u32..10u32 {
            if ((216u8 & 0x3du8) >= ((9223372036854775807i64 >> (i38 & 63)) as u8)) {
                let v40: u32 = u32::make(i38);
                let v41: S2 = pick::<S2>(false, (match v34 { 1 => a0.a, p42 @ 1..=314116777 => a0.b, 0x32 | 0x101 if (i38 < v40) => S2 { f0: a0.a.f0, f1: a0.b.f1, f2: a0.b.f2, f3: (match v34 { 70..74 => a0.b.f3, _ if false => a0.b.f3, 4294967295 => a0.a.f3, 0x1busize..=75 if (46774u16 > 40939) => a0.b.f3, w44 => Err(a0.a.f1) }) }, _ => a0.a }), S2 { f0: pick(true, a0.a.f0, a0.a.f0), f1: a0.b.f1, f2: a0.b.f2, f3: (match i38 { 0x0..=89 => a0.a.f3, 0x4d => a0.b.f3, _ => a0.a.f3 }) });
            } else if (((524287isize >> (-9i8 & 31)) < -1_224_046_675isize) != (28u16 >= 129u16)) {
                let mut v45: [u8; 3] = [(39u8 ^ 81u8); 3];
                let v46: i8 = 31i8;
                let mut v47: i32 = (-8_738_759_027_006_348_498i64 as i32);
            }
        }
    }
    let mut o48: Option<u32> = Some(4);
    while let Some(n49) = o48 {
        o48 = if n49 == 0 { None } else { Some(n49 - 1) };
        'l51: for i50 in 5u8..6 {
            let v52: i32 = i32::make(61186);
        }
        println!("f3 {v34:x<2b} {:?}", a0);
        let v53: i64 = Val::val(&v34);
    }
    let mut v54: (Option<i16>, S2) = (Some(v1), S2 { f0: a0.b.f0, f1: "rsc", f2: a0.a.f2, f3: pick(false, a0.a.f3, a0.b.f3) });
    let v55: bool = ('\u{e9}' < 'z');
    let mut v56: f32 = pick::<f32>((v54.1.f0.0 < ('b57: { if (false < v55) { break 'b57 { let b58: u64 = a0.a.f0.0; (b58 ^ a0.a.f0.0) }; } (if v55 { 14022458251783431415u64 } else { a0.b.f0.0 }) })), pick::<f32>((0x1fffi32 < ((v6 & 1073741823) + (v6 & 1073741823))), -39.188f32, -504939.488f32), 3.218f32);
    [v7; 2]
}

fn f5(a0: K1, a1: i16, a2: i16, a3: &i64, a4: Pair<&'static str>, a5: Option<bool>, a6: &mut [i8], a7: &mut S1, a8: &[i32]) -> Option<S3> {
    if let K1::V3 = a0 {
        if (-117i8 < (((false ^ true) || (false < true)) as i8)) {
            match a6 {
                [_, p1, p2, p3, ..] => {
                    *p1 ^= 1;
                }
                [..] => {
                    let mut v7: u32 = u32::make(35598);
                    let mut o8: Option<u32> = Some(5);
                    'l10: while let Some(n9) = o8 {
                        o8 = if n9 == 0 { None } else { Some(n9 - 1) };
                        (*a7).1.b = (a7.1.b % (a7.1.a | 1));
                        println!("f5 {:<5} {:?} {:011} {:?}", v7, a8, a2, a5);
                    }
                }
                [p4, -11, .., p5] => {
                    a7.4 = sub_i32(a7.4, (if false { (-((a0 as i32) >> 1)) } else { ((-1372599846i32 & 1073741823) - ((a7.0 << ((*a7).2 & 31)) & 1073741823)) }));
                    *p5 ^= 1;
                }
                [44 | i8::MAX, p6] => {
                }
                _ => {
                    let mut v11: Option<D1> = Some(D1 { id: 7, v: ((14 | 2147483648) - (0b1001100101010100100000111110010 & 2147483647u32)) });
                    print!("f5 | {:?}\n", 0u32);
                }
            }
        }
        'l13: for i12 in 0..a8.len() {
            let mut v14: Pair<Option<u32>> = (if (((match a0 { K1::V3 => a6[(a2 as usize) % a6.len()], K1::V0 => a6[(a2 as usize) % a6.len()], K1::V2 => a7.2, K1::V1 => a6[(a1 as usize) % a6.len()] }) != (a6[i12 % a6.len()] | a7.2)) == true) { Pair { a: Some(2_514_733_801u32), b: Some(0x13u32) } } else { (match a1 { p15 @ -28861i16..=77 => Pair { a: pick(false, Some((51u32 % (66u32 | 1))), Some(((3655301573u32 & 32767) * (297921494u32 & 32767)))), b: Some({ let b18: u32 = 2901552353u32; (b18 ^ 2_761_813_020u32) }) }, p16 @ -32_767..=53 => Pair { a: Some(1888467560u32), b: Some(mul_u32(0u32, 552292441u32)) }, _ => Pair { a: Some(51u32), b: Some(u32::make(54333)) } }) });
            let v19: u16 = ((*a7).3 % (a7.3 | 1));
            let mut o20: Option<u32> = Some(4);
            while let Some(n21) = o20 {
                o20 = if n21 == 0 { None } else { Some(n21 - 1) };
                let mut k22: u32 = 0;
                let v23: i8 = loop {
                    k22 += 1;
                    if k22 > 5 {
                        break (match i12 { 2_900_582_386 => (*a7).2, 0 | 92 | 2665285582usize | 3_928_603_847usize => ((*a7).2 >> (a1 & 7)), p24 @ 3553120057..=3648067229 => a6[(v19 as usize) % a6.len()], w25 => a6[w25 % a6.len()] });
                    }
                    a6[(v19 as usize) % a6.len()] = (('b26: { if ((204u8 | 223u8) != (39 / (13 | 1))) { break 'b26 a6[(a1 as usize) % a6.len()]; } a7.2 }) & pick::<i8>((175u8 <= 44), (({ let b27: i8 = (*a7).2; (b27 ^ a6[i12 % a6.len()]) } & 63) - (a6[(a2 as usize) % a6.len()] & 63)), (((0x46i8 >> (i12 & 7)) & 7) * (a6[i12 % a6.len()] & 0x7i8))));
                };
            }
            println!("f5 {:x<13} {:?} {:>3}", *a3, a0, a2);
        }
    }
    let mut v28: S0 = S0 { f0: pick(true, a1, 14_330i16), f1: (0 / ((a7.0 & 1073741823) + 1)), f2: a7.4, f3: [((30usize & 32_767) * (2usize & 32767usize))] };
    'l30: for i29 in -15i64..-14 {
        let mut k31: u32 = 0;
        'l32: while k31 < 4 {
            k31 += 1;
            println!("f5, {:#07x}, {:2}, {:X}", a2, false, a3);
            let mut o33: Option<u32> = Some(1);
            while let Some(n34) = o33 {
                o33 = if n34 == 0 { None } else { Some(n34 - 1) };
                let mut k35: u32 = 0;
                let v36: i32 = loop {
                    k35 += 1;
                    if k35 > 6 {
                        break v28.f1;
                    }
                    if ((v28.f3[(n34 as usize) % 1] as i8) < 28) {
                        continue;
                    }
                };
                f2(&H1 { g0: None, g1: Pair::new(Val::val(&a2), *a3), g2: (pick(true, 19u8, 8u8) >> (i8::make(7066) & 7)) }, &mut *a7, Some(pick(true, Some(pick::<f32>(true, 46.795f32, -13.573f32)), None)), D0 { id: 9, v: 2 });
                a7.2 &= a7.2;
            }
            a6[(a2 as usize) % a6.len()] = a7.2;
        }
        let _: Pair<u64> = a7.1;
    }
    match a1 {
        1371 | 27048 => {
            let mut v28: f32 = ((match a5 { None => 5.9e-16f32, Some(true) => pick(false, 80.168f32, 55.403f32), None => (80u8 as f32), Some(false) => -457097.5089f32, _ => (if false { -82.301f32 } else { 0.374f32 }) }) + (if (usize::make(37677) <= (2_160_565_050 >> (a8[(a2 as usize) % a8.len()] & 31))) { ('b40: { if (-1414113980isize >= 1_640_705_923) { break 'b40 (if false { 415040.7f32 } else { 77.978f32 }); } 37471.3f32 }) } else { 16777217.0f32 }));
        }
        68..84 => {}
        _ => {
            match a1 {
                -4403 | 34 => {
                    let v42: i32 = ((78i8 as i32) ^ (a0 as i32));
                    let Some(p43) = a5 else { return Some(S3(pick::<&'static str>(false, "0123456789", a4.b))); };
                }
                32 => {}
                0x1b..=99 => {
                    let v44: u32 = (((match a0 { K1::V0 => ((0x1u32 & 0x7fff) * (524_288u32 & 32767)), K1::V3 => ((9u32 | 2147483648) - (1_979_934_688u32 & 0x7fffffff)), K1::V2 => u32::make(18674), K1::V1 => ((96u32 & 2147483647) + (93589898u32 & 2147483647)) }) | 0x80000000u32) - (((1_773_875_836 | 0b10000000000000000000000000000000) - (1210292437 & 2147483647)) & 2147483647));
                    match a8 {
                        [p45] => {
                            let Some(p47) = a5 else { return Some(S3(a4.b)); };
                        }
                        [r46 @ ..] => {
                            match v44 {
                                0b0 => {
                                    let mut v48: u32 = u32::make(v44);
                                    let v49: Option<D0> = Some(D0 { id: 10, v: ((sub_u32(v48, 1u32) | 2147483648) - ((3931344440 | v48) & 2147483647)) });
                                }
                                1 => {}
                                2 => {}
                                3u32 => {
                                    let mut v50: M0 = M0::C;
                                }
                                0x4 => {
                                    let v51: char = pick(((*a7).1.a < a7.1.a), ('b52: { if ((true ^ true) | true) { break 'b52 '\u{1F600}'; } '\n' }), 'Q');
                                    if (!true) {
                                        return Some(S3("a"));
                                    }
                                }
                                5 => {}
                                6 => {}
                                _ => {}
                            }
                        }
                        _ => {
                            if ((match a5 { None => true, _ => false }) && ((845110021i32 / ((a8[(a2 as usize) % a8.len()] & 1073741823) + 1)) <= a8[(a1 as usize) % a8.len()])) {
                                return pick::<Option<S3>>(('\r' != pick::<char>(false, '\t', '\u{e9}')), None, pick::<Option<S3>>(false, None, Some(S3(a4.a))));
                            }
                            let v54: Option<D1> = f2(&H1 { g0: Some(D1 { id: 12, v: v44 }), g1: Pair { a: add_i64(2_726_517_651_872_785_539i64, -7475446176874765044i64), b: (*a3 ^ 9_223_372_036_854_775_807i64) }, g2: 84 }, a7, None, D0 { id: 11, v: (match a2 { 11 | 0x2a | 30_803 => v44, w53 => 3924399133u32 }) });
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let v55: f64 = pick(((93u32 ^ (28.355f32 as u32)) > (((79 % (0b0 | 1)) & 32767) * (((67 | 2147483648u32) - (0x0 & 2147483647)) & 32767u32))), pick((match a0 { K1::V1 => true, _ => false }), (pick(true, -26.502f64, -786076.741f64) + -471014.4f64), 0.0f64), -26.145f64);
    println!("f5 {:?}", a4);
    let v56: Option<D1> = Some(D1 { id: 13, v: u32::make(31049) });
    if (554033429isize < (-(13 >> 1))) {
        let v57: isize = (match a0 { K1::V1 if ((*a3 as u64) > (*a7).1.b) => 31isize, K1::V1 => 98isize, _ => (-((81isize / ((0x41d27e92isize & 1073741823) + 1)) >> 1)) });
        let mut k59: u32 = 0;
        while k59 < 0 {
            k59 += 1;
            let v60: i16 = (match a1 { -6394i16 => ((a2 & 127) * (a1 & 127)), -1 if (((v28.f0 & 16383) + (0b1001100010011i16 & 16383)) <= -15206) => a1, 9151 | 32767 => (!(if false { v28.f0 } else { v28.f0 })), 88 => ((a2 & 0x7f) * (a2 & 127)), w61 => ((w61 & 16383) - (80i16 & 16383)) });
            let mut v62: u16 = 32767;
        }
    } else {
        let mut o63: Option<u32> = Some(2);
        while let Some(n64) = o63 {
            o63 = if n64 == 0 { None } else { Some(n64 - 1) };
            let mut v65: H1 = H1 { g0: Some(D1 { id: 14, v: n64 }), g1: Pair { a: a1.val(), b: total(&a6[..]) }, g2: (((15 & 7) * (0b1100 & 0x7)) ^ (0x61u8 ^ 3)) };
            if (a0 != a0) {
                let mut o66: Option<u32> = Some(0);
                while let Some(n67) = o66 {
                    o66 = if n67 == 0 { None } else { Some(n67 - 1) };
                    let mut v68: i64 = (v65.g1.b / ((v65.g1.a & 4611686018427387903) + 1));
                    v65.g1.a &= ((if (32767i16 > a1) { v65.g1.a } else { both(&n67, &v68) }) ^ *a3);
                    f2(&H1 { g0: Some(D1 { id: 16, v: ((match a2 { 0x1ci16..73i16 => true, _ => false }) as u32) }), g1: ('b69: { if (82i64 != v68) { break 'b69 v65.g1; } Pair { a: *a3, b: (3i64 >> (v65.g1.a & 63)) } }), g2: ((v65.g2 ^ v65.g2) >> (pick(true, v28.f0, a1) & 7)) }, &mut *a7, Some(Some((v65.g2 as f32))), D0 { id: 15, v: 88 });
                }
                match &v56 {
                    Some(p70) => {
                        if let Some(true) = a5 {
                        }
                    }
                    None => {
                    }
                }
            } else if (73usize <= (match a2 { -5337i16 | 0i16 | 11194 => 0x7ece465usize, -10 => 0xc22495a5usize, w71 => 73usize })) {
            }
        }
    }
    None
}

fn f6(a0: &[u16], a1: &D0, mut a2: H1, mut a3: i16, a4: &mut (usize,)) -> K1 {
    let mut v1: u8 = a2.g2;
    'l3: for i2 in -16i64..=-10 {
        let v4: i8 = ((67 & 63i8) + (div_i8(28i8, pick(((*a4).0 >= a4.0), 52i8, 96i8)) & 63));
        let mut o5: Option<u32> = Some(3);
        while let Some(n6) = o5 {
            o5 = if n6 == 0 { None } else { Some(n6 - 1) };
            let mut o7: Option<u32> = Some(5);
            while let Some(n8) = o7 {
                o7 = if n8 == 0 { None } else { Some(n8 - 1) };
                let v9: [i64; 3] = pick(false, [a2.g1.a, a2.g1.a, ((a2.g1.a & 4611686018427387903) - (i2 & 4_611_686_018_427_387_903))], [56i64, -7_091_799_210_391_343_728i64, ((i2 & 4611686018427387903) - (i2 & 4611686018427387903))]);
                let v11: H0 = H0 { g0: Some(D1 { id: 17, v: ('b10: { if (v9[2] > v9[(n8 as usize) % 3]) { break 'b10 (*a1).v; } ((7u32 | 2147483648) - (3930429964u32 & 2147483647)) }) }), g1: total(&v9[..]) };
            }
            let v12: u16 = 31;
            let mut v13: u16 = pick::<u16>((!(0i32 >= 0x5b)), (if (97u64 != (56 >> (0x800000000000u64 & 63))) { a0[(a3 as usize) % a0.len()] } else { 30396u16 }), ((if (a0[(i2 as usize) % a0.len()] != 71) { (a3 ^ a3) } else { (a3 ^ a3) }) as u16));
        }
        let v14: u32 = u32::make(a1.v);
    }
    let mut v15: H1 = a2;
    let mut o16: Option<u32> = Some(4);
    'l18: while let Some(n17) = o16 {
        o16 = if n17 == 0 { None } else { Some(n17 - 1) };
        if (1990427968i32 < -1120315998i32) {
            return K1::V2;
        }
    }
    let mut v19: H0 = if ((91u64 == 16_797_906_790_849_257_290) && true) { H0 { g0: None, g1: v15.g1.b } } else { H0 { g0: Some(D1 { id: 18, v: (((a1.id ^ a1.v) | 2147483648) - (((a1.v & 2_147_483_647u32) + ((*a1).v & 2_147_483_647u32)) & 2147483647)) }), g1: v15.g1.b } };
    let mut v19: f32 = 2.0f32;
    let mut k21: u32 = 0;
    let v22: u64 = loop {
        k21 += 1;
        if k21 > 4 {
            break 0b1u64;
        }
        let mut v23: E1 = E1::V0;
        let mut k24: u32 = 0;
        let v26: u8 = 'l25: loop {
            k24 += 1;
            if k24 > 3 {
                break 'l25 v1;
            }
            let v27: D1 = D1 { id: 19, v: 4194304u32 };
        };
    };
    let v28: D0 = D0 { id: 20, v: a1.v };
    let v19: S0 = S0 { f0: ((a3 & 127) * (a3 & 0x7fi16)), f1: 1653578939, f2: 3i32, f3: (match a3 { _ => [(a3 as usize); 1] }) };
    let mut k30: u32 = 0;
    let v31: i8 = loop {
        k30 += 1;
        if k30 > 5 {
            break (((match k30 { 35..=74 => a4.0, p32 @ 34u32..=65 if false => v19.f3[(k30 as usize) % 1], 0 => v19.f3[(a3 as usize) % 1], w33 => v19.f3[0] }) ^ ((a4.0 | 2147483648) - (1038469982usize & 2_147_483_647))) as i8);
        }
        let v34: char = (v1 as char);
    };
    let mut o35: Option<u32> = Some(1);
    while let Some(n36) = o35 {
        o35 = if n36 == 0 { None } else { Some(n36 - 1) };
        let v37 = (pick(((v22 as i64) == (1025 & v15.g1.a)), (-293217.81f64), pick((true != false), (-1.0f64 % 57.915f64), -92.262f64)) + (-155034.2f64 / -129501.385f64));
        let v31: u8 = v15.g2;
    }
    let &(v41, S0 { f0: mut v42, f1: mut v43, f2: mut v44, f3: mut v45 }, Pair { a: v46, b: v47 }): &(char, S0, Pair<i32>) = &(if ((v19 == v19) | ((a3 != 21) & (v22 < v22))) { ('\u{e9}', v19, Pair { a: v19.f1, b: ((v19.f2 & 1073741823i32) - (v19.f1 & 0b111111111111111111111111111111i32)) }) } else { (if ((true ^ false) && (v19 != v19)) { pick((4.18e28f32 <= 4.4e7f32), ((if false { '_' } else { '\r' }), v19, Pair { a: mul_i32(v19.f2, v19.f1), b: ((v19.f2 & 1073741823) + (82i32 & 1073741823)) }), ('\u{ff}', v19, (if true { Pair::new((if false { v19.f1 } else { -1059787442i32 }), v19.f2) } else { Pair { a: v19.f2, b: (i32::MAX & -801418617i32) } }))) } else { ((66u8 as char), S0 { f0: v19.f0, f1: 0b101, f2: ((v19.f1 & 1073741823) - (v19.f2 & 1073741823)), f3: (match k21 { _ => [((v19.f3[(k21 as usize) % 1] & 32_767usize) * ((*a4).0 & 32767))] }) }, Pair::new((v19.f1 & i32::MIN), { let b40: i32 = 0x287b5ca1i32; (b40 ^ v19.f1) })) }) });
    K1::V3
}

impl S1 {
    fn f0(self) -> Option<&'static str> {
        let v1: i32 = (self.4 | (!-1385937457));
        let mut v2: i64 = ((((match v1 { i32::MAX => true, _ => false }) as i64) & 4611686018427387903) - (((65 & 4611686018427387903) - (8 & 4611686018427387903)) & 4611686018427387903));
        let v3: M0 = M0::C;
        let v4: D0 = D0 { id: 1, v: ((1_865_859_287 | 0xd1d8bb2cu32) << (((self.1.b & 9223372036854775807) + (self.1.a & 9223372036854775807u64)) & 31)) };
        println!("f0 | {:#X} | {:?} | {:?} | {:05}", v2, self, self, v1);
        let v5: M0 = M0::C;
        Some(pick(true, "0123456789", "0123456789"))
    }

    fn f4(&self, a0: S3) -> (i64,) {
        let v1: [f32; 611] = [-266094.512f32; 611];
        let mut v2: u32 = ((pick::<u32>((!('_' >= 'z')), (if (false != true) { pick(true, 65537u32, 4097u32) } else { 100u32 }), (2u32 ^ 44u32)) & 2147483647) + (({ let b3: u32 = pick(false, 1_164_306_798u32, 4294967295u32); (b3 ^ (false as u32)) } | add_u32((32769u32 >> (-2721243403693193465i64 & 31)), ((0x505566b6u32 | 0b10000000000000000000000000000000u32) - (89u32 & 2147483647)))) & 2147483647));
        if (pick::<u64>((v1 != v1), self.1.a, (matches!(v2, 0..1955704460u32) as u64)) <= (if matches!(v2, 0 | 44u32 | 1_051_212_174 | 4103015924) { { let b4: u64 = { let b5: u64 = (*self).1.b; (b5 ^ self.1.a) }; (b4 ^ (if true { (*self).1.a } else { 0xbf962d61ae9c6b49u64 })) } } else { (if (false != false) { (if false { self.1.a } else { 92u64 }) } else { self.1.b }) })) {
            let mut v6: i32 = pick::<i32>((pick((match v2 { 0b10001101110110111000101011000u32..=1_680_549_975 => true, _ => false }), self.0, 6i32) == self.0), (((28i32 / (((*self).4 & 0b111111111111111111111111111111) + 1)) & 1073741823i32) - (self.0 & 1073741823)), add_i32(self.4, ((if false { self.4 } else { self.4 }) ^ pick(false, (*self).0, self.4))));
            for i7 in 0..v1.len() {
                let mut v8: Option<u64> = ('b9: { if ((self.1.b >= (*self).1.b) ^ (match v6 { -1370313933..=-14 => true, _ => false })) { break 'b9 pick::<Option<u64>>(matches!(v6, 92), pick((false ^ true), Some(((*self).1.b << (self.2 & 63))), None), Some(7488824092616548484u64)); } Some((self.1.a | self.1.a)) });
                if ((v8 != v8) && (v8 != v8)) {
                    match pick::<char>((-52i8 < 85), ({ let b10: u8 = 216u8; (b10 ^ 157u8) } as char), ' ') {
                        p11 => {
                            let mut v12: M0 = M0::A(D1 { id: 4, v: 2 });
                        }
                    }
                    let mut v13: u8 = 1;
                    let mut v14: u16 = ((self.3 & 32767) + (((((self.3 | (*self).3) & 127) * (24 & 127)) << (5965405154078166644i64 & 15)) & 32767u16));
                }
                let v15 = E0::V1;
                if ((v8 == v8) | ((self.4 >= self.0) || (0x40u8 != 7))) {
                    break;
                }
            }
        } else if (4.79e14f32 >= (pick::<i32>(true, (*self).0, (*self).4) as f32)) {
            if (-6i64 != ('b16: { if (!(!false)) { break 'b16 -4089827305227358860i64; } -1_005_221_223_317_731_496i64 })) {
                let mut v17: u64 = (u64::make(51133) % ((((self.1.a & 9_223_372_036_854_775_807u64) + ((94usize as u64) & 9223372036854775807)) ^ (((*self).1.a & self.1.b) | ((*self).1.b << (629_991_050usize & 63)))) | 1));
                let mut v18: H0 = H0 { g0: Some(D1 { id: 5, v: v2 }), g1: (!0x1) };
            } else {
                let v19: f64 = 107345.0;
                let mut v20 = (230899625isize == ((isize::make(55734) & 32767) * (-2147483647 & 32767)));
                let v21: i32 = (!self.4);
            }
            let mut v22: K1 = K1::V1;
        } else {
            let v23: i32 = self.4;
        }
        let mut v24: M0 = M0::A(D1 { id: 6, v: v2 });
        fn l25(x0: i32, x1: f32, x2: u16, x3: f64) -> u64 {
            ((15_378_444_463_133_133_506 & 9223372036854775807) + (((94u64 >> ((if true { 8i16 } else { -10603i16 }) & 63)) & 51) & 9_223_372_036_854_775_807))
        }
        drop(v24);
        let v26: i64 = (((((true as i64) % (({ let b27: i64 = 576_460_752_303_423_489i64; (b27 ^ -5_416_142_018_955_427_359i64) } & 4_611_686_018_427_387_903) + 1)) & 4611686018427387903) + (1 & 4611686018427387903)) ^ 6138886508292671589);
        let mut v28: u16 = ((((self.3 & 127) * (self.3 & 127)) & 127) * ((((((self.3 & 32767) + (self.3 & 32_767u16)) | (self.3 | self.3)) | 32_768u16) - ((match v2 { 1 | 0xcu32 | 1474684481u32 | 0xd85b9a09 => (*self).3, 78 | 0x40000000 | 2587955375 => (*self).3, 0b110000 | 66 | 0x400000 => self.3, 17 => self.3, _ => 21u16 }) & 32767)) & 127));
        let mut v30: u16 = ((v28 % ((self.3 | v28) | 1)) << (((93u16 & 127) * (((v28 & (*self).3) % ((59087u16 >> (3i8 & 15)) | 1)) & 127)) & 15));
        if (132u8 < ((20 << (v30 & 7)) % ((70 | 99) | 1))) {
            let mut v31 = (((74.456f64 * 645437.0f64) - (-87.273f64 + 2.48e70f64)) * 3.90e-169f64);
        } else {
            let mut v32: [isize; 521] = [0x7fffffffisize; 521];
        }
        let mut v33: u16 = (isize::make(55947) as u16);
        let v34: Pair<E1> = pick(((!(6.52e-6f64 < -72.453)) || matches!(v26, 549755813887)), Pair { a: E1::V3((0b11100001u8 as char)), b: E1::V1 { x0: self.1.a } }, Pair::new(E1::V2, (if true { E1::V3((22u8 as char)) } else { E1::V3((45u8 as char)) })));
        ((&self).val(),)
    }
}

fn main() {
    let r1: Option<&'static str> = (S1(69, pick::<Pair<u64>>(false, Pair { a: u64::MAX, b: (0u64 << (0x2u16 & 63)) }, Pair::new(14u64, 8482578150073307894u64)), 0b1111110, ((49 | 32768) - (53534 & 32767u16)), (-2 ^ 256))).f0();
    println!("f0 -> {:?}", r1);
    for i2 in 7u64..8 {
        println!("main {:e} {:>2$}", i2, i2, 8);
        if (pick::<i32>(((91.332f64 % 104834.0f64) < (-2.5e3 + 888127.5132)), (!1073741825i32), ((-868271654i32 & 32767i32) * ((1i32 >> (1i16 & 31)) & 32767))) > (40 | i32::make(21144))) {
            let mut v3: i64 = { let b4: i64 = 1i64; (b4 ^ (!(1i64 & (!4_823_931_584_123_544_862i64)))) };
        }
        for i5 in 13u64..17 {
            match i2 {
                4 => {
                    println!("main, {:E}, {:e}, {:e}, {:012}", i2, i5, i2, i5);
                }
                5u64 => {
                    let v6: [f32; 6] = [(if false { 58.980f32 } else { 326817.3211f32 }), (51isize as f32), -91.299f32, (-55.487f32 / 79.520f32), pick::<f32>(false, -29.378f32, 7.40e23f32), 8.982f32];
                    let mut v7: i32 = 501887545;
                }
                6 => {}
                7 => {
                    let v8: [i32; 245] = (match r1 { None => [81i32; 245], _ => pick::<[i32; 245]>((68.928f64 == -22.824), [(if false { -456623729i32 } else { -2_147_483_647i32 }); 245], (match i2 { 5995823439881620888..0x533571a6be1acd9a => [(if true { 0x573ae0a1i32 } else { 92i32 }); 245], 32 => [5i32; 245], _ => [(-27.672f64 as i32); 245] })) });
                    let mut v10: f32 = ((match i5 { _ => pick::<f32>(false, 4.50e14f32, 70.696f32) }) * (match i2 { 11281966649056603380 if ((true != false) ^ (!true)) => (-22326i16 as f32), 7774965673274380167 => (v8[34] as f32), _ => 5.81e-23f32 }));
                }
                8u64 => {
                    if (70i16 > (-(((-944 & 127) * (0x3e & 127)) >> 1))) {
                        break;
                    }
                    if true {
                        let mut v12: usize = 863_515_983;
                        match i5 {
                            12 | 428_238_891_601_193_509 | 16381233054784739649u64 => {
                                let mut v14: H1 = H1 { g0: None, g1: Pair { a: -4805387126615568046i64, b: 0x1i64 }, g2: 180 };
                                match i5 {
                                    0x0..=74 => {
                                        if let Some("\u{1F600}!") = r1 {
                                            if (((match i2 { 67..70 => 0.5f64, 0u64 | 13_395_020_218_922_608_510 => 4.92e195f64, 89346398417431077..=576_460_752_303_423_487 => 4.65e32f64, 0x57u64 | 0xfcd2611a0fc61898 if (i32::make(45325) <= 739437794i32) => 9.98e-108f64, 0..19u64 if ((18i8 % ((70i8 & 63) + 1)) <= i8::make(66454)) => -523075.329f64, w16 => -752229.683068f64 }) * -83.268f64) <= (-90.502 + (((90_466_629isize & 1073741823) - (-521734888isize & 0x3fffffffisize)) as f64))) {
                                                if (((v14.g1.b < v14.g1.a) == (pick::<i32>(false, 36i32, -2010487786i32) != 95)) | (false && (match i2 { 30 => true, _ => false }))) {
                                                    let mut v17: D1 = D1 { id: 21, v: 4294967294 };
                                                } else if matches!(r1, Some("0123456789")) {
                                                    if (!(((!false) == (3i16 > -12934)) & (39i32 == 2147483646))) {
                                                        match r1 {
                                                            Some(p18) => {
                                                                let mut v20: [u16; 3] = pick::<[u16; 3]>((!((match r1 { Some(_) => 41u32, None if ((-2787438544875712901i64 as f32) != pick(true, 91.140f32, 7.83e15f32)) => 2_260_013_077u32, _ => 33u32 }) >= 3955097477)), [61_775u16, 0b111110001010000u16, 30u16], [0x48u16; 3]);
                                                            }
                                                            w19 => {
                                                                let v22: i64 = (v14.g1.a / (((((pick(false, 1u32, 16383u32) as i64) & 4611686018427387903i64) + (('b23: { if (!true) { break 'b23 (0x26f332fci32 as i64); } v14.g1.b }) & 4611686018427387903)) & 4611686018427387903i64) + 1));
                                                                let None = w19 else { break; };
                                                            }
                                                        }
                                                        let v12: K0 = (if ((match i2 { u64::MAX => 6707137509819314349u64, w25 => i5 }) > ((i5 >> (v14.g2 & 63)) / (i2 | 1))) { K0::V2 } else { K0::V1 });
                                                        let v26: Pair<i64> = (if (-504973770isize != 517368341) { pick::<Pair<i64>>(((!true) & false), Pair { a: i64::make(92835), b: (v14.g1.a / ((v14.g1.b & 4611686018427387903) + 1)) }, Pair { a: -7867513596630980933i64, b: v14.g1.b }) } else { (if (0x3au32 <= ((2738118353u32 | 2147483648) - (4294967294u32 & 0b1111111111111111111111111111111))) { v14.g1 } else { pick::<Pair<i64>>((true & false), pick(true, Pair { a: v14.g1.a, b: v14.g1.b }, v14.g1), Pair { a: 9_223_372_036_854_775_806i64, b: v14.g1.b }) }) });
                                                    } else if (566_526_612u32 >= ((25 ^ 83) | ((12 & 2147483647) + (3_099_441_904 & 2147483647)))) {
                                                        if (!true) {
                                                            let v27: char = pick((!(pick(false, -22.139f64, -34.580f64) <= -75.935)), (v14.g2 as char), (u8::make(60187) as char));
                                                            let v28 = (if matches!(v12, 4_294_967_295) { K1::V2 } else { K1::V1 });
                                                            let mut v29: i16 = pick(true, ((-12_819i16 & 16383) - (('b30: { if (v14.g1.b <= v14.g1.b) { break 'b30 32_766i16; } ((-29392i16 & 127) * (-32768i16 & 0b1111111)) }) & 16_383)), ((if matches!(i5, 0x1 | 38) { 64i16 } else { i16::make(46258) }) << ((match v28 { K1::V3 if (((50811u16 | 32_768) - (10u16 & 32767)) >= (match v12 { 0 => 18755u16, 23 => 26568u16, 3_013_071_659 => 58976u16, 2..=47 => 76u16, p31 @ 53..=77 if false => 59466u16, w32 => 31u16 })) => 22i16, _ => 255i16 }) & 15)));
                                                        } else {
                                                            let v33: [i32; 587] = (match i5 { 60 => [60i32; 587], p34 @ 417108698405359321..=15141974657346932910 => pick((i5 <= p34), [37i32; 587], [-129112924i32; 587]), p35 => [14i32; 587] });
                                                        }
                                                        let v36: Option<D1> = Some(D1 { id: 22, v: (u32::make(9007) << (0xf5124541u32 & 31)) });
                                                        let v37: S2 = S2 { f0: (u64::make(39786),), f1: "line\nbreak", f2: (match i5 { 4069u64..0x1000 => None, p38 @ 549_755_813_889..=8076369593612681412 => Some(p38.twice()), p39 @ 3289727323307197742..=0xfffffffffffffffe if (true && (true > true)) => Some((5822361416174211887i64 / ((v14.g1.a & 4611686018427387903) + 1))), w40 => None }), f3: Ok((match r1 { Some(_) => v14.g1.a, _ => v14.g1.a })) };
                                                    } else {
                                                        let v43: u64 = { let b44: u64 = (i5 % (i2 | 1)); (b44 ^ ((mul_u64(i2, (1548448481u32 as u64)) & 9223372036854775807) + (i5 & 9223372036854775807))) };
                                                        v14.g1.b = mul_i64(v14.g1.b, (('b45: { if (v12 == v12) { break 'b45 v43; } i2 }) as i64));
                                                        if (((22.168f32 + -54.267f32) + 7.71e-27f32) > ((--77.654f32) - (match v12 { 1023 => 1.844f32, 43 | 2295297363 if (!(1426510340u32 > 0)) => -45.998f32, _ => 995485.818f32 }))) {
                                                            break;
                                                        }
                                                    }
                                                    let v47: H0 = H0 { g0: Some(D1 { id: 23, v: 3_137_987_609 }), g1: 1455783117497187841 };
                                                } else {
                                                    let None = r1 else { continue; };
                                                    let mut v12: u16 = ((({ let b49: u16 = 15163u16; (b49 ^ 0xedcau16) } & (if true { 86u16 } else { 74u16 })) / (0xb116 | 1)) << ((((50isize >> (v14.g2 & 31)) & 32767) * (-1_571_695_640isize & 32767isize)) & 15));
                                                    if ('\0' < ((match v12 { 0x3d..=u16::MAX => 114u8, 0..=33 => v14.g2, 0x45u16 => v14.g2, 6666 => v14.g2, 0b1100 => v14.g2, _ => v14.g2 }) as char)) {
                                                        let v12: (usize,) = ((60usize & 8191usize),);
                                                        let mut v52: i32 = (((14 & 1073741823i32) - (-492907650 & 1073741823)) ^ 0xacd55d9);
                                                        let Some(p53) = r1 else { continue; };
                                                    } else {
                                                        match i5 {
                                                            17136594931211870721..0b1110110111010001011010100100101111011110101001001010001000100111u64 if (r1 == r1) => {
                                                                let v56: H0 = H0 { g0: Some(D1 { id: 24, v: (((0b110010u32 & 32767) * (61 & 32_767)) & { let b55: u32 = 0xf6a39b23u32; (b55 ^ 99u32) }) }), g1: (-(v14.g1.b >> 1)) };
                                                                let v57: &'static str = "x y z";
                                                            }
                                                            w54 => {
                                                                let mut v58 = pick((match r1 { Some(_) => true, _ => false }), pick::<K1>(((3882341559u32 >> (-326592190i32 & 31)) < ((4040331245u32 & 2147483647) + (4294967294u32 & 2147483647))), K1::V0, K1::V3), K1::V1);
                                                            }
                                                        }
                                                    }
                                                }
                                            } else if (('b59: { if (v14.g1.a < v14.g1.a) { break 'b59 v14.g1.a; } (v14.g1.b & v14.g1.a) }) < v14.g1.a) {
                                                let v60: i16 = ({ let b61: i16 = i16::make(31282); (b61 ^ i16::make(40631)) } / ((((-14448 & 16383) + (28638 & 16383)) & 16383) + 1));
                                                if let None = r1 {
                                                    let mut v62: u8 = v14.g2;
                                                    let mut v63: f32 = ((if (pick::<bool>(true, true, true) < pick::<bool>(false, false, true)) { v14.g2 } else { 61u8 }) as f32);
                                                    let v64: i64 = ((if (((v60 & 16383) - (v60 & 16383)) <= v60) { v60 } else { v60 }) as i64);
                                                } else {
                                                    println!("main {:#b}", build::<i64>(536));
                                                }
                                                let mut v65: [u32; 354] = ('b66: { if (match v12 { 134_217_728usize => true, _ => false }) { break 'b66 (match v12 { 2607341357 => [(0b10101u32 << (v14.g1.b & 31)); 354], 35usize if true => [2_007_322_682u32; 354], _ => [u32::make(18193); 354] }); } [700748918u32; 354] });
                                            } else {
                                                let v68: i32 = (511 | 498512376);
                                                let mut v69: H0 = H0 { g0: Some(D1 { id: 25, v: 6 }), g1: ((v14.g1.b & 4611686018427387903) + (v14.g1.a & 4_611_686_018_427_387_903)) };
                                            }
                                        }
                                        drop(v14);
                                    }
                                    _ => {}
                                }
                            }
                            33 if (r1 != r1) => {}
                            _ => {}
                        }
                    } else if (!((75.410f32 != 8.74e19f32) == true)) {
                        let mut v70: D0 = D0 { id: 26, v: (63 & (-59.645f32 as u32)) };
                        print!("main, {:01}, {}, {:?}, {:e}\n", i2, i2, r1, i2);
                    }
                }
                9u64 => {}
                _ => {}
            }
        }
    }
    let mut m71: [i32; 3] = [0x42i32, i32::make(80153), -11i32];
    let mut m72: [u32; 6] = [((3853832296u32 | 2147483648) - (79u32 & 2147483647u32)); 6];
    let r73: Result<u32, u8> = f1(&m71[1..3], &mut m72[..3], D0 { id: 27, v: 0x63 }, (match r1 { Some("rsc") => (-9112794488327871026i64,), _ => ((i64::MIN ^ -6339215769077204704i64),) }), (m71[0] % ((m71[0] & 1_073_741_823) + 1)));
    println!("f1 -> {:?}", r73);
    let mut m74: H1 = H1 { g0: Some(D1 { id: 28, v: ((m72[4] << (3_785_625_696_872_215_582i64 & 31)) >> (-1i16 & 31)) }), g1: Pair::new((11i64 % ((0i64 & 4611686018427387903) + 1)), i64::MAX), g2: u8::make(25251) };
    let mut m75: S1 = S1(m71[0], Pair::new(0x19u64, 1u64), 32, 37_008, ((-1460533265 & 1073741823) - (m71[2] & 1073741823)));
    let r76: Option<D1> = f2(&m74, &mut m75, Some(Some(590565.0628f32)), D0 { id: 29, v: ((pick(true, 51u32, m72[3]) & 2147483647) + (m72[1] & 2147483647)) });
    let r77: [i32; 2] = f3(Pair { a: pick(false, S2 { f0: (m75.1.a,), f1: "", f2: Some(((m74.g1.b & 4611686018427387903) + (89i64 & 4611686018427387903))), f3: Err("back\\slash") }, S2 { f0: (64u64,), f1: "caf\u{e9}", f2: Some(m74.g1.a), f3: Err("x y z") }), b: S2 { f0: (0xabcf763b1b9f2db3u64,), f1: "", f2: pick(false, None, Some((15i64 ^ m74.g1.a))), f3: Ok((1i64 << (m75.3 & 63))) } });
    println!("f3 -> {:?}", r77);
    let r84: [i32; 2] = f3(Pair { a: S2 { f0: (0x58u64,), f1: pick::<&'static str>(true, "hello", "line\nbreak"), f2: (match r73 { Ok(1..=10) => Some(sub_i64(m74.g1.b, m74.g1.a)), Err(80) => Some(i64::make(62048)), Err(2u8 | 15 | 182u8) => Some(pick::<i64>(false, m74.g1.b, m74.g1.a)), _ => Some((match r1 { Some(_) => m74.g1.a, Some("0123456789") => m74.g1.b, w79 => m74.g1.b })) }), f3: Ok(-2_121_318_471_927_283_370i64) }, b: S2 { f0: (match r73 { Ok(p80) => ((0x80000u64 ^ m75.1.b),), Ok(p81 @ 89..=u32::MAX) => ((13_055_352_831_365_660_041u64 % (m75.1.a | 1)),), Err(0x10) => (m75.1.a,), Ok(0u32) => ((4_152_246_984_424_052_700u64 & m75.1.b),), Ok(p82) if ((681197.21f64 - -95.366f64) <= pick(true, -66.939f64, 0.5f64)) => (pick(false, 17686932503132594191u64, m75.1.a),), _ => (m75.1.b,) }), f1: "back\\slash", f2: None, f3: Ok((m74.g1.a & m74.g1.a)) } });
    println!("f3 -> {:?}", r84);
    let mut m85: i64 = m74.g1.b;
    let mut m86: [i8; 1] = [m75.2; 1];
    let mut m87: S1 = S1(48, m75.1, m86[(m85 as usize) % 1], (66 | m75.3), m75.0);
    let mut m88: [i32; 4] = [(m87.4 << (m75.1.b & 31)); 4];
    let r93: Option<S3> = f5(K1::V2, pick((0b1000011i32 == r77[(m85 as usize) % 2]), (32767i16 | 72i16), div_i16(-32767i16, 0x74e3i16)), (match m85 { 32 => 44i16, 4_238_503_664_730_355_285 => 52i16, -3715665002870832202 | 1643649850874993864 if matches!(m85, 6980332052291649803 if ('\'' != 'z')) => 8i16, -8391198463142895549i64 if (52usize < add_usize(0usize, 0x54usize)) => -2i16, _ => 1i16 }), &m74.g1.a, Pair { a: pick(true, "0123456789", "quote\"q"), b: "0123456789" }, (match m85 { 0 if ((match m85 { p90 @ -7_683_001_124_012_185_307i64..=9_223_372_036_854_775_806 => m87.1.a, -16..-13 => m87.1.b, -20..-17 => m87.1.b, 0b101111..95 => m87.1.b, 9 => m87.1.a, w91 => 12_252_874_628_764_844_014u64 }) == (58 & 45)) => Some(false), _ => Some(false) }), &mut m86, &mut m75, &m71[0..1]);
    println!("f5 -> {:?}", r93);
    let mut m94: i64 = (m74.g1.a | ((m74.g1.b & 4_611_686_018_427_387_903) - (m85 & 4611686018427387903)));
    let mut m95: [i8; 5] = [m87.2, (i8::MIN | m75.2), m87.2, m75.2, pick::<i8>(false, 70i8, 24i8)];
    let mut m96: S1 = S1(0x1618e74c, pick::<Pair<u64>>(false, m75.1, m87.1), m87.2, 45, pick(true, m87.4, m75.0));
    let mut m97: [i32; 6] = [0x7ed6b8c4i32, (-(-1035617119i32 >> 1)), m87.0, i32::make(24578), (-(76i32 >> 1)), 567_401_959i32];
    let r99: Option<S3> = f5(K1::V2, ((2047 & -6812) | 97), (({ let b98: i16 = 1i16; (b98 ^ 49i16) } & 16_383) + (48 & 16383)), &m94, pick::<Pair<&'static str>>((9u16 != m75.3), pick(false, Pair::new("", "\u{1F600}!"), Pair { a: "x y z", b: "rsc" }), Pair { a: "tab\there", b: "quote\"q" }), Some(pick(false, false, true)), &mut m86, &mut m96, &m88);
    println!("f5 -> {:?}", r99);
    let v100 = (match r1 { None => K1::V2, None if ((38u16 as i32) >= pick(false, m88[1], r84[0])) => K1::V3, _ => K1::V2 });
}
