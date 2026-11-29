// fuzz seed 757239 hazard 0.01
#[derive(Clone, Copy, Debug, PartialEq)]
struct S0 {
    f0: u32,
    f1: Option<u32>,
    f2: Option<u32>,
    f3: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct S1 {
    f0: Pair<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum E0 {
    V0(i32, u32),
    V1 { x0: usize, x1: u16 },
    V2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum K0 {
    V0 = 235,
    V1 = 387,
}

struct D0 {
    id: u32,
    v: u16,
}

impl Drop for D0 {
    fn drop(&mut self) {
        println!("drop D0 {} {}", self.id, self.v);
    }
}

struct D1 {
    id: u32,
    v: i16,
}

impl Drop for D1 {
    fn drop(&mut self) {
        println!("drop D1 {} {}", self.id, self.v);
    }
}

struct D2 {
    id: u32,
    v: u16,
}

impl Drop for D2 {
    fn drop(&mut self) {
        println!("drop D2 {} {}", self.id, self.v);
    }
}

struct H0 {
    g0: isize,
    g1: D2,
}

struct H1 {
    g0: Result<u64, u8>,
    g1: D2,
}

impl Drop for H1 {
    fn drop(&mut self) {
        println!("drop H1");
    }
}

enum M0 {
    A(D2),
    B(u32),
    C,
    R { d: D2, x: i32 },
}

enum M1 {
    A(D0),
    B(u32),
    C,
    R { d: D2, x: i32 },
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
        self.f0.val() + self.f3.val()
    }
}

impl Val for S1 {
    fn val(&self) -> i64 {
        self.f0.val()
    }
}

const C0: [u32; 33] = [2245388408u32; 33];
const C1: [u16; 32] = [14883u16; 32];
const C2: S0 = S0 { f0: 3_113_793_265, f1: Some(4129656337u32), f2: Some(0x2e61db3fu32), f3: 2513838691942369697 };

fn add_u16(a: u16, b: u16) -> u16 {
    if a > u16::MAX - b { a } else { a + b }
}

fn add_u64(a: u64, b: u64) -> u64 {
    if a > u64::MAX - b { a } else { a + b }
}

fn add_u8(a: u8, b: u8) -> u8 {
    if a > u8::MAX - b { a } else { a + b }
}

fn div_i16(a: i16, b: i16) -> i16 {
    if b == 0 || (a == i16::MIN && b == -1) { a } else { a / b }
}

fn div_u16(a: u16, b: u16) -> u16 {
    if b == 0 { a } else { a / b }
}

fn mul_i32(a: i32, b: i32) -> i32 {
    let p = a as i64 * b as i64;
    if p > i32::MAX as i64 || p < i32::MIN as i64 { a } else { a * b }
}

fn mul_u64(a: u64, b: u64) -> u64 {
    if a < 4294967296 && b < 4294967296 { a * b } else { a ^ b }
}

fn f0(a0: H0, mut a1: i64, a2: Pair<S0>, a3: &[bool], mut a4: u64, a5: i8) -> u64 {
    match a3 {
        [_, r1 @ ..] => {
        }
        _ => {
        }
    }
    let v2: Pair<S1> = Pair { a: S1 { f0: Pair::new(u8::MAX, 255u8) }, b: S1 { f0: Pair { a: 0b10011100u8, b: 84u8 } } };
    println!("f0 | {:x} | {:->8b} | {:#X}", a1, a1, (1592889877isize / (({ let b3: isize = a0.g0; (b3 ^ a0.g0) } & 1073741823) + 1)));
    let v4: i64 = (((((if a3[(a1 as usize) % a3.len()] { 6_892_524_818_625_644_756i64 } else { 37i64 }) & 4611686018427387903) - (C2.f3 & 4611686018427387903i64)) & 2147483647i64) * ((((4 % ((a2.a.f3 & 4611686018427387903) + 1)) & 4_611_686_018_427_387_903i64) + (C2.f3 & 4611686018427387903i64)) & 2147483647));
    let v5: D2 = D2 { id: 1, v: C1[17] };
    match v4 {
        -2 => {
            if a3[(v4 as usize) % a3.len()] {
                println!("f0 {:+6} {} {:?} {}", C0[(v4 as usize) % 33], C1[(a5 as usize) % 32], 'a', a4);
                let mut v6: i32 = (match a1 { 20 => i32::make(a2.b.f0), 88..90 => (55i32 | 557339077i32), _ => 2_147_483_647i32 });
                'l9: for i8 in 0b10000u32..20 {
                    let mut v10: isize = { let b11: isize = ((((a0.g0 & 32_767) * (a0.g0 & 32767)) & 32767) * (a0.g0 & 32_767)); (b11 ^ isize::make(i8)) };
                    match v6 {
                        p12 @ -1..=63 if a3[(p12 as usize) % a3.len()] => {}
                        p13 @ -340_925_727..=0 => {
                            let v15: S1 = S1 { f0: v2.a.f0 };
                            let mut v16: S0 = a2.a;
                        }
                        w14 => {}
                    }
                    if a3[(a4 as usize) % a3.len()] {
                        return a4;
                    }
                }
            } else {
                match a5 {
                    i8::MIN..77i8 if matches!(v4, 71 if (!a3[(a1 as usize) % a3.len()])) => {}
                    _ => {}
                }
            }
        }
        -1 => {
            for i18 in 0usize..=6 {
                let v19: Option<[isize; 2]> = Some([a0.g0; 2]);
                let mut v20: f32 = ((1.92e-14f32 as f32) * 657771.0f32);
            }
            println!("f0{:?}{:8}", a3, a1);
        }
        0 => {}
        0x1 => {
            let mut v21: Option<&'static str> = pick((v2 == v2), pick::<Option<&'static str>>(false, pick(a3[(a1 as usize) % a3.len()], Some("x y z"), None), None), pick((1995324765i32 == 154077076i32), (match a1 { 84i64 | 4109378301521794376 if a3[(a1 as usize) % a3.len()] => Some("0123456789"), _ => Some("hello") }), Some("x y z")));
            let v23: i16 = (-2 << ({ let b24: u16 = ((C1[(a4 as usize) % 32] & 32767) + (65535u16 & 32767)); (b24 ^ v5.v) } & 15));
        }
        2 => {
            let v25: i64 = ((!(!a3[(a4 as usize) % a3.len()])) as i64);
        }
        0x3 => {
            let mut v26: i32 = (((pick::<i32>(a3[(a4 as usize) % a3.len()], 2_097_151i32, 127i32) ^ 66) & 1073741823) - (1311129853 & 1073741823));
        }
        _ => {
            match a4 {
                14501905461726359328..0xc9411e2edc7f2f3fu64 if (8654577175087601135i64 <= a2.b.f3) => {
                    let v28: bool = true;
                }
                5780895672307701999 => {
                    if (((false || a3[(v4 as usize) % a3.len()]) & (-1i32 <= 2i32)) != (C1[16] != u16::make(a2.b.f0))) {
                        let v29: (f32, u32) = (31.980f32, 37u32);
                        let mut v30: u32 = (((((a0.g1.id ^ 1091130332) & 2147483647) + (1807673507 & 2_147_483_647)) & 2147483647) + ((u32::make(a2.b.f0) << (both(&a1, &C2) & 31)) & 2147483647u32));
                        let v31: i8 = a5;
                    } else if (v2.a.f0.b == v2.b.f0.b) {
                        let mut v32: D1 = D1 { id: 3, v: 74 };
                    }
                }
                29..40 => {
                    let v33: i64 = (((1073741824 % (((match a4 { 0x42..=5096161807345578123 => C2.f3, w34 => v4 }) & 4611686018427387903) + 1)) & 2147483647) * (pick::<i64>((C0 == C0), ((v4 & 4611686018427387903) + (a2.b.f3 & 4611686018427387903i64)), (-(90i64 >> 1))) & 2147483647));
                }
                0x17e74e1f2567626du64..1722431278170989171 => {}
                _ => {
                    let mut v35: D2 = D2 { id: 4, v: (C1[14] << (4294967294usize & 15)) };
                }
            }
            let mut v36: Option<D1> = Some(D1 { id: 5, v: (-1 % ((32_767 & 16383) + 1)) });
        }
    }
    println!("f0, {}, {:e}, {}", C0[(a1 as usize) % 33], C0[(a4 as usize) % 33], 227_526_383_712_938_525i64);
    println!("f0 | {:#x} | {:4.1} | {:e}", 29usize, "0123456789", (380_644_367i32 & 0x74bd078ai32));
    let mut v37 = ((('b38: { if (a3[(v4 as usize) % a3.len()] && a3[(a4 as usize) % a3.len()]) { break 'b38 -1_141_126_966i32; } i32::make(a0.g1.id) }) & 1_073_741_823i32) + ((({ let b39: i32 = -1i32; (b39 ^ 221988470i32) } & 1073741823) - (i32::make(a0.g1.id) & 0x3fffffff)) & 1073741823));
    let v40: i16 = (46 << ((((!v37) & 0x7fff) * ((v37 ^ v37) & 32767)) & 15));
    match a1 {
        2147483648 => {
            let mut v42: i16 = { let b43: i16 = { let b44: i16 = v40; (b44 ^ (v40 % ((v40 & 16383) + 1))) }; (b43 ^ v40) };
            let v45: H1 = H1 { g0: Ok(a4), g1: v5 };
        }
        -4000251998075777139 => {
            match a1 {
                -2 => {}
                -1i64 => {
                    let v46: usize = ((match v37 { p47 @ -863784284..=1785827987i32 => 2734054506usize, -1300079678 => 0usize, p48 @ 5..=26i32 => 42usize, -2106097822 => 248_572_436usize, 1025i32 if (false ^ false) => 59usize, w49 => 42usize }) / (('b50: { if (v37 == -1_424_227_648) { break 'b50 ((2usize & 2147483647) + (401079767usize & 2_147_483_647)); } 0usize }) | 1));
                }
                0 => {
                    let v51: u64 = (((a4 / (54 | 1)) & 9223372036854775807) + (('b52: { if (a3[(a5 as usize) % a3.len()] | a3[(v4 as usize) % a3.len()]) { break 'b52 ((a4 & 2147483647) * (11_295_326_598_102_157_173u64 & 2_147_483_647)); } a4 }) & 9223372036854775807));
                    println!("f0, {:#014X}, {:?}", ((56u8 ^ v2.b.f0.a) << (1603987100usize & 7)), a2);
                }
                0x1 => {
                    a4 = (match v37 { -235237074 | 2_147_483_647 => (a4 % (a4 | 1)), 140022079..140_022_107i32 => add_u64(a4, a4), w53 => ((a4 | 9223372036854775808u64) - (a4 & 9223372036854775807)) });
                    if true {
                        return a4;
                    }
                }
                2 => {}
                0x3 => {
                    let mut v54: &'static str = "line\nbreak";
                }
                4 => {
                    let mut v37: Option<usize> = Some(0x83ff7cc2usize);
                    let v56: u32 = (a0.g1.id << (a0.g1.v & 31));
                }
                0x5 => {
                    let mut v57: D2 = D2 { id: 6, v: (C1[30] >> (v40 & 15)) };
                    let mut v58: f32 = (((if a3[(v4 as usize) % a3.len()] { '\u{1F600}' } else { 'a' }) as u8) as f32);
                }
                _ => {
                    println!("f0 {:_^8x} {:#07b}", a1, v40);
                }
            }
        }
        -43..0b0 => {}
        w41 => {}
    }
    let mut v59: D1 = D1 { id: 7, v: v40 };
    drop(v59);
    u64::make(a0.g1.id)
}

fn f4(a0: u64, a1: bool, a2: &mut [i16], a3: [i32; 2], mut a4: K0) -> Option<S0> {
    let v1: i64 = ((C2.f3 & 2147483647) * ((a4 as i64) & 2147483647));
    let v2: [Result<i32, &'static str>; 6] = [Err(""), Ok(a3[0]), Ok(a3[1]), Ok(a3[(a0 as usize) % 2]), Err("rsc"), Ok(a3[(v1 as usize) % 2])];
    let mut v3: M0 = if (C2.f0 != C2.f0) { M0::C } else { M0::C };
    let mut v4: D1 = D1 { id: 21, v: a2[(a0 as usize) % a2.len()] };
    let v5: bool = (u16::make(75624) == C1[(v1 as usize) % 32]);
    fn l6(x0: i32, x1: i32) -> u64 {
        ((22_512u16 & ((C1[(x1 as usize) % 32] & 32767) + (0u16 & 32767))) as u64)
    }
    fn l7(x0: f64, x1: usize, x2: u64, x3: f64) -> u8 {
        55
    }
    None
}

fn f6(a0: (Option<i32>, S1), a1: &[i64], a2: &mut [i16], a3: &mut [i64], a4: &[[i32; 2]]) -> Result<i32, K0> {
    fn l1(x0: i8, x1: i32, x2: i8) -> u32 {
        ((C2.f0 & 32767) * (0 & 32767u32))
    }
    println!("f6 {:#b} {:?} {}", C1[3], a0, (if (C2.f3 <= C2.f3) { (92.63f64 * 188175.2f64) } else { 358922.943f64 }));
    for i2 in 0usize..=0 {
        let v3: bool = false;
    }
    let mut v4: i32 = pick::<i32>(((-626913.7f32 / 829960.1064f32) > 3.9e20f32), ((4294967295u32 as i32) ^ 57i32), (!(-20i32 << (-16i8 & 31))));
    let v5: usize = pick::<usize>(((-1702178405isize & 47isize) >= isize::make(83712)), 2673974847usize, pick((false || false), (526928718usize ^ 2817506452usize), ((2483838499usize & 32767) * (0b1110101011001000100111110111111usize & 32767))));
    Ok(a4[v5 % a4.len()][(v4 as usize) % 2])
}

fn f7(mut a0: D1, a1: &mut Option<(f32,)>) -> i32 {
    let v1: u32 = (((3u32 & 0x7fffffff) + (pick(false, 57u32, C2.f0) & 2147483647)) & (((64 >> (24usize & 31)) | 2147483648) - (((C2.f0 & 32767) * (C0[18] & 32767)) & 2147483647)));
    let v2: M0 = M0::A(D2 { id: 29, v: C1[22] });
    let v3: D2 = if matches!(v1, 14..=536_870_911) { D2 { id: 30, v: pick(false, 60u16, C1[(v1 as usize) % 32]) } } else { D2 { id: 31, v: C1[12] } };
    let mut v4: E0 = E0::V0(1355567020, v1);
    print!("f7 | {:#>0b}\n", (match v4 { p5 if (v4 != p5) => 2u64, E0::V1 { x0: p6 @ 25..=940_237_963, x1: 83..98 } => 7_493_640_547_493_671_623u64, _ => 92u64 }));
    if let E0::V0(-1_429_606_791, p7) = v4 {
        let v8: K0 = K0::V0;
        let mut v3: u64 = f0(H0 { g0: (-2147483648 & 24), g1: v3 }, ((-3486141066471964408 & 4611686018427387903) - (C2.f3 & 4611686018427387903)), Pair { a: S0 { f0: a0.id, f1: C2.f2, f2: C2.f1, f3: C2.f3 }, b: C2 }, &[false, false, true, false], pick(true, 11180437823184235817u64, 16u64), (-127i8 & 27));
        let v10: K0 = (if (!(18778.7f32 > 2.36e-13)) { pick::<K0>((!false), v8, K0::V0) } else { (if (412_095_417i32 <= 12577585) { v8 } else { v8 }) });
    } else {
        let E0::V2 = v4 else { return ('b11: { if (match v4 { E0::V0(_, _) => true, _ => false }) { break 'b11 0b1011001i32; } 2089821579i32 }); };
    }
    match v1 {
        18 => {}
        0x43..=83 => {
            a0.id /= (C2.f0 | 1);
        }
        0b11111 | 2929085501 | 0b11000001010100000000000111001110u32 => {
            let mut k15: u32 = 0;
            while k15 < 2 {
                k15 += 1;
                let mut v1: E0 = E0::V0(4, 2056003453);
                println!("f7{:#014x}{:.6}{:?}", ((65_534u16 as u32) ^ v3.id), -1.55f32, v4);
                let _ = v3;
            }
        }
        _ => {}
    }
    let v17: [u8; 2] = ('b18: { if (0u64 == 84) { break 'b18 [0x7fu8, 0b10100110u8]; } [35u8, 19u8] });
    if let E0::V2 = v4 {
        let mut v19: u32 = { let b20: u32 = (v1 ^ 2u32); (b20 ^ (v3.id / ((v3.id | 3791719767u32) | 1))) };
    }
    2_147_483_646
}

impl S0 {
    fn f3(&mut self, a0: &[i64], a1: &[u64], a2: Option<E0>, a3: u8, a4: Option<D1>, a5: &[Pair<isize>], a6: D1, a7: &mut [Pair<u16>], a8: u32, a9: Option<(i32, i64, bool)>) -> f64 {
        let mut o1: Option<u32> = Some(3);
        while let Some(n2) = o1 {
            o1 = if n2 == 0 { None } else { Some(n2 - 1) };
            let mut v3: D2 = D2 { id: 13, v: C1[(a8 as usize) % 32] };
            match a1 {
                [p4] => {
                    let mut v8: f32 = (((-1813264298isize >> (46i16 & 31)) | pick(true, 0isize, 2033563041isize)) as f32);
                }
                [..] => {
                }
                [p5, p6, p7, 20u64] => {
                }
                [47..0b1100001] => {
                    let mut v9: Pair<Result<u16, &'static str>> = Pair::new(Ok(C1[(a8 as usize) % 32]), Ok(11012u16));
                    println!("f3{:*>8}{:.7}{}", C1[7], (a3 as f32), a8);
                }
                _ => {
                    if (match a8 { 41 => true, _ => false }) {
                        if (!((false && false) || matches!(a8, 900_101_381..900101419u32))) {
                            let mut v10: u16 = first(&C1[..], 11397u16);
                        }
                    } else if (!(2_946_384_212u32 != self.f0)) {
                        self.f3 /= ((((6633943276361816067 & 2147483647) * ((!29i64) & 2_147_483_647)) & 4611686018427387903) + 1);
                        'l12: for i11 in 15u8..15u8 {
                            let v13: i32 = ((-2121992042 & 1073741823) + ((((0x3d0739ddisize & 1073741823) + (-1938248852isize & 1073741823)) as i32) & 1073741823));
                        }
                    }
                    if let Some((p14, -5458689270918909973, false)) = a9 {
                        match a1 {
                            [28..65, p15, 76] => {
                            }
                            [.., p16, 0u64] => {
                                if matches!(p14, -31..-1) {
                                    if let None = a2 {
                                        if let None = a2 {
                                            let mut v17: Option<D1> = Some(D1 { id: 14, v: a6.v });
                                            println!("f3, {:?}, {:?}", *self, v3.id);
                                        }
                                        println!("f3 {:#?} {:e}", a5, C0[(n2 as usize) % 33]);
                                        let v3: char = pick::<char>((first(&C0[..], C2.f0) == C2.f0), '\t', '_');
                                    }
                                    let mut v3: bool = ('b20: { if (!(true ^ false)) { break 'b20 false; } true });
                                    let v21: Option<D0> = None;
                                } else if (matches!(p14, -49..-6) || (false || true)) {
                                    let mut v22: M0 = M0::B(a8);
                                    let mut v23: u64 = f0(H0 { g0: 1518636163, g1: D2 { id: 16, v: 72 } }, (((*self).f3 & 4611686018427387903) + (self.f3 & 4_611_686_018_427_387_903)), pick(false, Pair::new(C2, *self), Pair { a: S0 { f1: C2.f1, f2: C2.f1, f3: C2.f3, ..C2 }, b: *self }), &[false, true, true, false], *p16, (!85));
                                    let v24: D0 = D0 { id: 17, v: v3.v };
                                } else if true {
                                    println!("f3, {:>4$}, {:*>1}, {:_<8o}, {:?}", p16, pick::<char>((false | true), (if false { '9' } else { '\t' }), (if true { '\'' } else { '~' })), p14, a1, 2);
                                    match &a4 {
                                        Some(p25) => {
                                            let t26: E0 = E0::V0(65, 87);
                                            println!("f3{:?}{:x>6o}{:?}{:014}", t26, (a6.id & C0[32]), a1, C0[(n2 as usize) % 33]);
                                        }
                                        None => {
                                            let v27: Pair<E0> = pick((-859772.1f32 > -47.867f32), (if matches!(a3, 67u8..=78) { Pair { a: E0::V1 { x0: 4088792, x1: C1[(n2 as usize) % 32] }, b: E0::V0(694_284_636, a6.id) } } else { Pair::new(E0::V2, E0::V0(p14, a8)) }), Pair::new(E0::V2, E0::V1 { x0: 0, x1: C1[15] }));
                                        }
                                    }
                                } else {
                                    let v28: i64 = -2944877815328879977;
                                    let mut v29: D2 = v3;
                                }
                                let v30: i32 = i32::make(a6.id);
                            }
                            [] => {
                                let mut v31: i32 = { let b32: i32 = -11i32; (b32 ^ (((85u64 as i32) & 32767) * (-353811908i32 & 32_767))) };
                                let v33: i32 = (('b34: { if (a6.v != a6.v) { break 'b34 p14; } ((v31 & 1073741823) - (v31 & 0x3fffffff)) }) >> ((100isize % ((pick::<isize>(true, 0x1ffisize, -1855366260isize) & 1073741823) + 1)) & 31));
                            }
                            [_] => {
                                let mut v35: i16 = ((match a2 { Some(E0::V1 { x0: p36, x1: _ }) => a6.v, None => a6.v, Some(_) if (-62.502f64 < -41.323) => -19401i16, _ => a6.v }) ^ (3 << (u16::make(a6.id) & 15)));
                            }
                            _ => {
                                let mut v38: K0 = K0::V1;
                                let mut v39: [u8; 110] = (match v38 { K0::V0 => pick::<[u8; 110]>(true, [a3; 110], [98u8; 110]), K0::V1 => [a3; 110] });
                            }
                        }
                        let mut v40: u32 = (*self).f0;
                    }
                }
            }
        }
        let v41: &'static str = "tab\there";
        let v41: (u64, E0) = (a1[(a8 as usize) % a1.len()], E0::V2);
        let mut v43: D2 = D2 { id: 18, v: 8428 };
        let mut k44: u32 = 0;
        let v45: f64 = loop {
            k44 += 1;
            if k44 > 5 {
                break -67828.069f64;
            }
            let mut v46: f32 = (((100.0f32 * 24947.0f32) + -82.325) * (if (a6.v <= a6.v) { (39.506f32 % -148365.840478f32) } else { -628292.123357f32 }));
            let v47: u8 = ((a3 | 77) % (a3 | 1));
            let mut v48: usize = ((usize::make(self.f0) & 32767) * (((1051128222usize | 2147483648) - (2799079426 & 2147483647)) & 32_767));
        };
        if let Some(_) = a9 {
            let v49: i16 = i16::make(a8);
            let t50: Option<u64> = (if (a3 != a3) { Some(v41.0) } else { Some(v41.0) });
            println!("f3, {:012}, {:?}, {:?}, {:?}", v49, v41, C2, t50);
        }
        let v51: [char; 110] = ['\''; 110];
        let &(_, v53, v54): &(u64, i64, i64) = &(v41.0, C2.f3, (*self).f3);
        print!("f3{:?}{:?}\n", a0, a0);
        let mut k55: u32 = 0;
        while k55 < 4 {
            k55 += 1;
            let mut v56: (Pair<u16>, Pair<f64>, u16) = (a7[(k55 as usize) % a7.len()], Pair { a: v45, b: v45 }, v43.v);
            let v57: D0 = D0 { id: 19, v: C1[6] };
            match a2 {
                Some(p58) => {
                    let mut v60: u16 = v43.v;
                }
                Some(E0::V1 { x0: 0x7..=2127557485usize, x1: 0b1100010111000000..50660 }) => {
                    v43.v = ((((64 & 127u16) * (C1[31] & 127)) & 127) * (v57.v & 127));
                    let v61: Option<D2> = Some(D2 { id: 20, v: (C1[31] << (1_779_206_521isize & 15)) });
                }
                None => {}
                _ => {}
            }
        }
        (((v45 * 15.83) + (v45 + v45)) * v45)
    }

    fn f5(self, a0: &[u16], a1: &mut [i64], a2: &mut H0) -> i8 {
        let v1: H1 = H1 { g0: Ok(10686194937303701373u64), g1: D2 { id: 22, v: ((a2.g1.v & 0x7fu16) * (a2.g1.v & 127)) } };
        let v2: i32 = -533917373;
        let v3: isize = a2.g0;
        let v4: H1 = v1;
        let mut v5: i64 = (((((a1[(v2 as usize) % a1.len()] % ((C2.f3 & 4611686018427387903) + 1)) & 2147483647) * (self.f3 & 2147483647)) & 4_611_686_018_427_387_903) + (self.f3 & 4611686018427387903));
        println!("f5 {:?} {:?} {:08}", v2, C2, v3);
        let mut v6: isize = v3;
        let v7 = (a0[(v2 as usize) % a0.len()] == div_u16(((a0[(v5 as usize) % a0.len()] | 32_768u16) - (a2.g1.v & 32767)), (v4.g1.v >> (1_886_138_639i32 & 15))));
        let v8: D2 = D2 { id: 24, v: a0[(v2 as usize) % a0.len()] };
        let _ = v4;
        print!("f5 | {:?} | {} | {:?}\n", self, v3, C2);
        let mut v9: usize = ((79603952 | 0x80000000) - (pick((1384935713676927702u64 <= 2147483647), (if v7 { 81usize } else { 27usize }), (v7 as usize)) & 2147483647));
        let mut v10: D2 = if (self == C2) { D2 { id: 25, v: (v8.v | v8.v) } } else { if (262143u64 >= 7_855_223_135_868_609_750) { D2 { id: 26, v: (v6 as u16) } } else { D2 { id: 27, v: ((23949u16 & 32767) + (a0[(v5 as usize) % a0.len()] & 32_767)) } } };
        let v11: Option<D1> = Some(D1 { id: 28, v: (21_217 >> (-32i8 & 15)) });
        41
    }
}

impl S1 {
    fn f1(&self, a0: &[u8], a1: &mut [i32], a2: &mut [u64]) -> i32 {
        let v1: D1 = D1 { id: 8, v: div_i16(127i16, 46i16) };
        let mut v1: bool = false;
        let mut v3: u8 = add_u8(self.f0.a, ((72u8 & 7) * ((*self).f0.b & 0x7u8)));
        println!("f1{}", { let b4: usize = 11usize; (b4 ^ ((91usize | 2147483648) - (0b100000000000000000000001usize & 2147483647))) });
        for i5 in 0..a0.len() {
            let mut v6: i32 = ((first(&a1[..], ((a1[(v3 as usize) % a1.len()] & 32_767) * (a1[i5 % a1.len()] & 32767))) & 32767) * ({ let b7: i32 = (a1[i5 % a1.len()] << (1553767831i32 & 31)); (b7 ^ first(&a1[..], a1[(v3 as usize) % a1.len()])) } & 32767));
        }
        match a1 {
            [p8, ..] => {
                print!("f1, {:e}, {:#o}\n", *p8, *p8);
                let v3: [u64; 591] = (if (!(*p8 >= *p8)) { (if (2892958179usize > 0x1) { [1u64; 591] } else { pick(true, [a2[(v3 as usize) % a2.len()]; 591], [0b1001101100101001111000010100101111101101011101010110111111100101u64; 591]) }) } else { (match v3 { 0 => [a2[(v3 as usize) % a2.len()]; 591], w12 => [a2[(w12 as usize) % a2.len()]; 591] }) });
                *p8 ^= 1;
            }
            [p9, p10, _, _] => {
                let v13: S1 = pick::<S1>(((1i32 > *p10) == (v1 ^ v1)), S1 { f0: self.f0 }, *self);
                let v14: f64 = (if v1 { ((7.57e-196f64 / 64.45f64) + 8.72e140f64) } else { (match v3 { 11..60 => 17.533f64, 0x12..=41 if (-3_683_225_189_452_318_289i64 == C2.f3) => -1.0f64, 7 if (0x2di16 != 12127) => -487075.72f64, w15 => 40.136f64 }) });
                *p9 ^= 1;
            }
            [] => {
                let mut v16: Option<D1> = Some(D1 { id: 10, v: (-(0x37 >> 1)) });
                match &v16 {
                    Some(p17) => {
                    }
                    None => {
                        let v18: i32 = ((1794313387 & 1073741823) - (((61i32 & 32767) * (53 & 32767)) & 1073741823));
                        println!("f1 | {:E} | {} | {:?}", 9i64, v3, C2);
                    }
                }
            }
            _ => {
            }
        }
        let mut o19: Option<u32> = Some(0);
        while let Some(n20) = o19 {
            o19 = if n20 == 0 { None } else { Some(n20 - 1) };
            let mut v21: Option<D0> = Some(D0 { id: 11, v: (C1[13] / (C1[1] | 1)) });
            let mut v22: i64 = C2.f3;
            let mut v23: u16 = C1[6];
        }
        (a1[(v3 as usize) % a1.len()] & a1[(v3 as usize) % a1.len()])
    }

    fn f2(&mut self, a0: H1, a1: &[i32], a2: &mut [f32; 4], a3: Option<D1>, a4: &mut i32) -> Result<u64, &'static str> {
        let mut v1 = *a4;
        let mut v2: u64 = (59 / ((true as u64) | 1));
        match v1 {
            -2 => {
                let v3: K0 = K0::V0;
            }
            -1 => {
                v1 = mul_i32(v1, ((a1[(v2 as usize) % a1.len()] & 32767) * ((*a4 | 64) & 32767)));
            }
            0i32 => {
                let mut v4 = (if (-1274i16 <= -1499) { '\u{1F600}' } else { pick::<char>((2782578262usize <= 0b1110100100110101011100110001000), '\u{1F600}', '0') });
                for i5 in 4u32..5 {
                    match &a3 {
                        Some(p6) => {
                            let mut v7: i64 = 26;
                            match (!25i8) {
                                i8::MIN..=75 => {}
                                p8 => {}
                            }
                        }
                        None => {
                        }
                    }
                    let mut v9: i64 = (a1[(i5 as usize) % a1.len()] as i64);
                    let v10: M0 = if (18026964889580160728u64 >= v2) { M0::C } else { M0::A(D2 { id: 12, v: 64_084 }) };
                    if (!(C1 != (if true { [a0.g1.v; 32] } else { C1 }))) {
                        let mut v11: i64 = { let b12: i64 = i64::MAX; (b12 ^ ('b13: { if (C2.f3 != C2.f3) { break 'b13 v9; } (6980743539030909453i64 | v9) })) };
                        let mut o14: Option<u32> = Some(0);
                        while let Some(n15) = o14 {
                            o14 = if n15 == 0 { None } else { Some(n15 - 1) };
                            let mut v16: i32 = ((*a4 & 1073741823) - (((match v2 { 27..=15084247263247092698 => v1, 2707523597357579260u64 if (a1[(v9 as usize) % a1.len()] <= a1[(v2 as usize) % a1.len()]) => *a4, 44..=80 => v1, 3098203688952218115..3098203688952218126u64 => a1[(v2 as usize) % a1.len()], _ => v1 }) / (((v1 ^ 32) & 1073741823) + 1)) & 1073741823));
                        }
                    }
                }
            }
            1 => {
                let mut v18: u64 = (('b19: { if (true || false) { break 'b19 (match v2 { 120079211720584203 => v2, 0x78c65601222859a..=16969573362868390089 => 3222396324380283888u64, 320_450_765_597_846_193 if (false | false) => v2, w20 => 2u64 }); } ((v2 & 9223372036854775807) + (v2 & 0x7fffffffffffffff)) }) ^ v2);
                let mut v21: &'static str = "hello";
            }
            2 => {}
            0b11 => {
                let mut v22: u8 = (((pick(true, self.f0.a, self.f0.a) & 127) + (self.f0.a & 127)) >> ((-1i16 & (if true { 39i16 } else { 92i16 })) & 7));
                let v23: u64 = ((v2 & 9223372036854775807) + (u64::make(a0.g1.id) & 9_223_372_036_854_775_807));
            }
            _ => {
                for i24 in 15u32..18 {
                    println!("f2 | {:?} | {}", v1, *a4);
                }
                let v1: bool = false;
            }
        }
        ('b26: { if (pick(false, 4.54e1f32, a2[(v2 as usize) % 4]) == (a2[(v1 as usize) % 4] as f32)) { break 'b26 Err("hello"); } Ok(v2) })
    }
}

fn main() {
    let mut m1: [bool; 4] = [false, false, true, true];
    let r2: u64 = f0(H0 { g0: (0isize >> (273u16 & 31)), g1: D2 { id: 32, v: (3u8 as u16) } }, C2.f3, Pair { a: C2, b: S0 { f0: C0[9], f1: C2.f1, f2: C2.f2, f3: 41 } }, &m1[0..2], (1_073_741_824 & 42), -16);
    println!("f0 -> {:b}", r2);
    let v3: H0 = H0 { g0: ((566970557 & 32767) * (10 & 32767)), g1: D2 { id: 33, v: C1[(r2 as usize) % 32] } };
    let mut m4: S1 = S1 { f0: Pair { a: 8u8, b: 32u8 } };
    let mut m5: [u8; 6] = [m4.f0.b; 6];
    let mut m6: [i32; 1] = [1048088878i32];
    let mut m7: [u64; 6] = [r2, r2, r2, 3530647688263426935u64, r2, 89u64];
    let r8: i32 = m4.f1(&m5, &mut m6[..1], &mut m7[4..6]);
    println!("f1 -> {}", r8);
    let mut m9: S1 = S1 { f0: m4.f0 };
    let mut m10: [u8; 5] = [m9.f0.a; 5];
    let mut m11: [i32; 4] = [m6[(r8 as usize) % 1], m6[(r2 as usize) % 1], r8, 954184099i32];
    let mut m12: [u64; 4] = [r2; 4];
    let r13: i32 = m4.f1(&m5[1..4], &mut m6[..1], &mut m12);
    println!("f1 -> {:X}", r13);
    match r13 {
        -1333446331 => {
            let v15: Pair<E0> = ('b16: { if ((m9.f0.a == m5[(r13 as usize) % 6]) & (C0[(r13 as usize) % 33] < C0[12])) { break 'b16 Pair::new(E0::V0(r13, 787_380_794), E0::V1 { x0: 97, x1: C1[(r13 as usize) % 32] }); } Pair::new(E0::V0(m6[0], v3.g1.id), E0::V0(m11[(r13 as usize) % 4], 70)) });
        }
        _ => {
            let mut v17: H1 = H1 { g0: Err(m10[(r2 as usize) % 5]), g1: D2 { id: 34, v: add_u16(v3.g1.v, v3.g1.v) } };
        }
    }
    let mut m18: [i32; 6] = [19i32; 6];
    let mut m19: [f32; 4] = [-19.592f32, -37.642f32, -68.224f32, 16777217.0f32];
    let r20: Result<u64, &'static str> = m4.f2(H1 { g0: Ok(m7[3]), g1: D2 { id: 35, v: (m5[4] as u16) } }, &m11[1..2], &mut m19, None, &mut m18[0]);
    println!("f2 -> {:?}", r20);
    let mut m21: [i32; 6] = [2062128184i32, m6[(r13 as usize) % 1], r8, m18[(r2 as usize) % 6], 0x29c3e32ei32, m11[(r13 as usize) % 4]];
    let mut m22: [f32; 4] = [m19[(r8 as usize) % 4], m19[3], m19[(r2 as usize) % 4], m19[(r2 as usize) % 4]];
    let mut m23: i32 = (true as i32);
    let r24: Result<u64, &'static str> = m4.f2(H1 { g0: Err(m5[(r2 as usize) % 6]), g1: D2 { id: 36, v: C1[13] } }, &m11, &mut m19, Some(D1 { id: 37, v: (6i16 >> (6usize & 15)) }), &mut m21[(r8 as usize) % 6]);
    println!("f2 -> {:?}", r24);
    let mut m25: S0 = S0 { f0: C2.f0, f1: C2.f1, f2: C2.f1, f3: C2.f3 };
    let mut m26: [i64; 1] = [0i64; 1];
    let mut m27: [u64; 5] = [0u64; 5];
    let mut m28: [Pair<isize>; 6] = [Pair { a: v3.g0, b: -10isize }, Pair { a: -1783660434isize, b: -17isize }, Pair::new(v3.g0, v3.g0), Pair { a: -91_697_258isize, b: v3.g0 }, Pair::new(v3.g0, 8isize), Pair { a: v3.g0, b: v3.g0 }];
    let mut m29: [Pair<u16>; 5] = [Pair::new(C1[(r8 as usize) % 32], C1[27]), Pair { a: v3.g1.v, b: 16_834u16 }, Pair { a: C1[24], b: C1[(r8 as usize) % 32] }, Pair { a: v3.g1.v, b: 39u16 }, Pair::new(v3.g1.v, v3.g1.v)];
    let r30: f64 = m25.f3(&m26[0..1], &m7, None, m10[(r13 as usize) % 5], None, &m28[2..6], D1 { id: 38, v: -27300 }, &mut m29[3..5], (v3.g1.id ^ C0[(r2 as usize) % 33]), Some((m21[2], 39i64, m1[(r2 as usize) % 4])));
    println!("f3 -> {}", r30);
    let mut m31: [i16; 6] = [30533i16; 6];
    let r32: Option<S0> = f4((m7[(m23 as usize) % 6] >> (m12[(m23 as usize) % 4] & 63)), (m1 == m1), &mut m31, [m18[(m23 as usize) % 6], 0b1000011i32], K0::V1);
    println!("f4 -> {:?}", r32);
    let mut m33: [u16; 6] = [C1[9]; 6];
    let mut m34: [i64; 6] = [C2.f3; 6];
    let mut m35: H0 = H0 { g0: m28[(m23 as usize) % 6].b, g1: D2 { id: 39, v: 0x48 } };
    let r36: i8 = m25.f5(&m33[1..=1], &mut m26[..1], &mut m35);
    println!("f5 -> {:+13}", r36);
    let mut m37: [u16; 6] = [C1[(r13 as usize) % 32], m29[(r13 as usize) % 5].a, v3.g1.v, m35.g1.v, m29[2].a, 34u16];
    let mut m38: [i64; 5] = [C2.f3; 5];
    let r39: i8 = C2.f5(&C1[5..6], &mut m26[..1], &mut m35);
    println!("f5 -> {:^10}", r39);
    let mut m40: [i16; 5] = [m31[2], m31[0], m31[(r2 as usize) % 6], m31[1], m31[3]];
    let mut m41: [i64; 1] = [m26[(r8 as usize) % 1]; 1];
    let mut m42: [[i32; 2]; 3] = [[-772_519_026i32, m21[1]], [m21[0], m11[(r2 as usize) % 4]], [m18[(r39 as usize) % 6], r13]];
    let r43: Result<i32, K0> = f6((Some(m42[(r13 as usize) % 3][(r13 as usize) % 2]), m9), &m38[1..=4], &mut m40[1..2], &mut m41[..1], &m42[2..3]);
    println!("f6 -> {:?}", r43);
    let mut m44: Option<(f32,)> = Some((m19[(r2 as usize) % 4],));
    let r45: i32 = f7(D1 { id: 40, v: m40[2] }, &mut m44);
    println!("f7 -> {}", r45);
    let v46: S1 = m9;
    let mut k47: u32 = 0;
    'l48: while k47 < 4 {
        k47 += 1;
        m18[(r13 as usize) % 6] %= ((m6[0] & 1073741823) + 1);
        m27[(r13 as usize) % 5] <<= (('b49: { if (!false) { break 'b49 m35.g0; } (v3.g0 % ((0x3isize & 1073741823) + 1)) }) & 63);
        if (m12[(k47 as usize) % 4] != first(&m7[..], m7[(r8 as usize) % 6])) {
            let v50: u64 = (((m7[(r8 as usize) % 6] | r2) & 2147483647) * (((0x0 & 2147483647) * (r2 & 2147483647)) & 2_147_483_647));
        }
    }
    let v51: Result<i32, K0> = f6((match r36 { _ => (Some(r13), S1 { f0: v46.f0 }) }), &m41[0..1], &mut m31[..3], &mut m26[..1], &m42[2..3]);
    let v52: i8 = (if matches!(r45, -98071458) { i8::make(14513) } else { ((r39 >> (m21[5] & 7)) << (u64::make(47463) & 7)) });
}
