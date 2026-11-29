// fuzz seed 2441 hazard 0.03
#[derive(Clone, Copy, Debug, PartialEq)]
struct S0 {
    f0: bool,
    f1: i32,
    f2: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct S1 {
    f0: S0,
    f1: (u32, u32),
    f2: Result<u32, u8>,
    f3: i16,
    f4: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct S2 {
    f0: i32,
    f1: f64,
    f2: (u16, i32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum E0 {
    V0,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum E1 {
    V0(i8, i32, f64),
    V1 { x0: usize, x1: i32 },
    V2,
    V3,
    V4,
}

fn add_i64(a: i64, b: i64) -> i64 {
    if (b > 0 && a > i64::MAX - b) || (b < 0 && a < i64::MIN - b) { a } else { a + b }
}

fn add_u32(a: u32, b: u32) -> u32 {
    if a > u32::MAX - b { a } else { a + b }
}

fn sub_i32(a: i32, b: i32) -> i32 {
    if (b < 0 && a > i32::MAX + b) || (b > 0 && a < i32::MIN + b) { a } else { a - b }
}

fn f0(mut a0: i16, a1: E1, a2: &[S1], a3: S0, a4: &f32, a5: &mut &'static str) -> i64 {
    let mut v1: &'static str = *a5;
    let mut k2: u32 = 0;
    let v3: f32 = loop {
        k2 += 1;
        if k2 > 2 {
            break 100.0f32;
        }
        if ((a3.f1 / ((a3.f1 & 1073741823) + 1)) == (a2[(a0 as usize) % a2.len()].f0.f1 | a3.f1)) {
            continue;
        }
        let mut v4: bool = a2[(k2 as usize) % a2.len()].f0.f0;
    };
    let v5: u32 = a2[(a0 as usize) % a2.len()].f4;
    let v6: i8 = -128;
    let E1::V2 = a1 else { return 90i64; };
    let mut v7 = (((a3.f2 & 1073741823i32) - (((a2[(a0 as usize) % a2.len()].f0.f1 & 1073741823) + (a3.f2 & 1073741823)) & 1073741823)) < (((a3.f2 >> (a0 & 31)) & 1073741823) - (a3.f1 & 1073741823)));
    let v8: S0 = a3;
    match a0 {
        13640..13683 => {
            let mut v10: u32 = (a2[(a0 as usize) % a2.len()].f1.1 / (v5 | 1));
            let t11: S1 = a2[(v5 as usize) % a2.len()];
            print!("f0 | {:#x} | {} | {:?}\n", a0, v6, t11);
        }
        -17038 | -9847i16 | 47 | 77 => {
            let mut v12: char = (if (((856_907_736u32 | 2147483648) - (a2[(v5 as usize) % a2.len()].f4 & 2147483647)) != a2[(k2 as usize) % a2.len()].f1.1) { (if (44597u16 > 49087) { '~' } else { '\u{7f}' }) } else { 'Q' });
            if let E1::V3 = a1 {
                let v13: &'static str = v1;
            } else {
                match v5 {
                    4u32 => {
                        if (((38u8 ^ 34u8) ^ 17u8) <= (249 ^ 249)) {
                            let mut v14: [&'static str; 5] = [v1, *a5, v1, v1, "quote\"q"];
                        } else if ((v6 ^ v6) != v6) {
                            if let p15 = a1 {
                                print!("f0{:+.2}{}{:+12}{}\n", *a4, v7, a0, v3);
                                match ((7.66e32f64 as i32) | a2[(v6 as usize) % a2.len()].f0.f2) {
                                    69..=795_957_746 if (-3398416416093384184i64 == 6) => {}
                                    w16 => {
                                        let v17: i32 = (({ let b18: i32 = v8.f1; (b18 ^ ((16i32 & 32767) * (a3.f2 & 32767i32))) } & 1_073_741_823) - (a3.f1 & 1073741823));
                                    }
                                }
                                let mut v19: u64 = (((100.0f64 * -81.294f64) * (6.59e199f64 / -9.542f64)) as u64);
                            } else {
                                print!("f0 {:E} {:?} {} {v8:?}\n", k2, a3, v3);
                            }
                            let mut v20: i64 = (0b10000000000000000000000000000000000000000000000000000000000000 >> ((0x44i64 & 1411698395556971896i64) & 63));
                        } else if a3.f0 {
                            let mut v21: i8 = v6;
                            print!("f0{:14}{:?}\n", v12, v8);
                            if a3.f0 {
                                return ((0x12 & 4611686018427387903) - ((if a3.f0 { 9223372036854775807i64 } else { 16i64 }) & 4611686018427387903));
                            }
                        } else {
                            let v22 = (((55i64 as f32) * (*a4 - 83.680f32)) <= (-(v3 * *a4)));
                        }
                        if ((6012242369767628901i64 == 0b1110i64) == (!v7)) {
                            unreachable!();
                        }
                    }
                    5 => {
                        let v23: S1 = S1 { f0: a3, f1: a2[(k2 as usize) % a2.len()].f1, f2: a2[(a0 as usize) % a2.len()].f2, f3: a0, f4: a2[(a0 as usize) % a2.len()].f1.0 };
                    }
                    6u32 => {}
                    7u32 => {
                        let mut v24: u32 = (if ((v7 ^ v7) ^ (v3 < 858154.71)) { a2[(v5 as usize) % a2.len()].f4 } else { ((a2[(v6 as usize) % a2.len()].f1.1 & v5) & ((0xbe003be7u32 & 32767) * (a2[(a0 as usize) % a2.len()].f1.1 & 32767))) });
                        if (match v24 { _ => true, _ => false }) {
                            let mut v25: i32 = ((((a2[(k2 as usize) % a2.len()].f0.f1 & 1073741823) - ((-a3.f2) & 1073741823)) & 1_073_741_823) + (v8.f1 & 1073741823));
                        } else {
                            let v26: bool = (a2[(v5 as usize) % a2.len()].f4 == ((((a2[(a0 as usize) % a2.len()].f1.1 & 32767) * (a2[(v24 as usize) % a2.len()].f4 & 32767)) | 2147483648) - (((a2[(k2 as usize) % a2.len()].f4 | 2147483648) - (a2[(v24 as usize) % a2.len()].f1.0 & 2147483647)) & 2147483647)));
                            if ((match a0 { _ => true, _ => false }) || (-26181i16 != a2[(v6 as usize) % a2.len()].f3)) {
                                a0 = (-18 ^ (a2[(v6 as usize) % a2.len()].f3 << ((80u64 & 95u64) & 15)));
                                println!("f0, {:X}, {:03}", v8.f1, ((*a4 / *a4) as i32));
                                let v27: Option<f64> = Some(4294967296.0f64);
                            }
                        }
                    }
                    0b1000 => {}
                    9 => {
                        let v28: bool = v7;
                    }
                    10 => {}
                    11u32 => {}
                    _ => {}
                }
                match k2 {
                    1u32 => {}
                    2 => {
                        let mut v29: bool = (!(!(10688560932279076045u64 >= 86)));
                    }
                    3u32 => {}
                    4u32 => {
                        let t30: S0 = v8;
                        println!("f0 | {:?} | {}", t30, a2[(a0 as usize) % a2.len()].f3);
                    }
                    5 => {
                        println!("f0, {:*<8}", v7);
                        let v31: u32 = 2653481401;
                    }
                    6 => {
                        if v7 {
                            return (match k2 { 90 => 18i64, w32 => 0x0i64 });
                        }
                        let mut v33: (E0,) = (E0::V0,);
                    }
                    7 => {}
                    _ => {}
                }
            }
        }
        11 => {
            let mut v34: i16 = ((a0 & 127) * (-32767 & 0b1111111));
        }
        -2 | 33 | 32063i16 => {}
        _ => {
            match v6 {
                p35 @ 79..=0x7ei8 => {
                    'l39: for i38 in 0..a2.len() {
                        let v40: u8 = 0b100010;
                        let v41 = E0::V0;
                    }
                }
                -128 => {
                    println!("f0{:>4$}{:014}{:6}{:>8}", { let b42: i64 = -1_407_139_799_947_377_955i64; (b42 ^ 6973583799765670234i64) }, v5, k2, (148925694isize / ((((94isize & 1073741823) - (67isize & 1073741823)) & 1073741823) + 1)), 1);
                    if (a3 == a2[(a0 as usize) % a2.len()].f0) {
                        let mut v43: u64 = 12650584459069814272;
                        print!("f0{:>3$}{:?}{:?}\n", 3709068446usize, a1, a4, 7);
                    }
                }
                54..98 if (a2[(k2 as usize) % a2.len()].f0.f0 || true) => {
                    print!("f0, {:>3$}, {}, {:#o}\n", 59u64, k2, v5, 7);
                    let v44: char = '\0';
                }
                p36 @ 15..=0x7e if (match a0 { -31885i16..=32_767 => true, _ => false }) => {}
                -127 | -104 | 0xb | 54 => {
                    for i45 in 0..a2.len() {
                        let mut v46: i16 = a0;
                        if a3.f0 {
                            return ((1 & 4611686018427387903) - ({ let b47: i64 = 64i64; (b47 ^ 86i64) } & 4611686018427387903));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    (if ((if a2[(a0 as usize) % a2.len()].f0.f0 { v5 } else { a2[(v5 as usize) % a2.len()].f4 }) < ((17 | 2_147_483_648u32) - (k2 & 0x7fffffffu32))) { ((2199023255551i64 & 2147483647) * (255i64 & 2147483647)) } else { add_i64(17_592_186_044_415i64, 9007199254740991i64) })
}

fn f2() -> Option<E1> {
    let mut v1: Option<f64> = Some(-33.995f64);
    if (((45829u16 & 32767) + (((69u16 & 32767) + (75u16 & 32767)) & 32767)) < 0b111010) {
        if (85u8 != 241) {
            return Some(E1::V2);
        }
        let v2: f64 = v1?;
        match v1 {
            None if (23u64 <= 1468375702758072725) => {}
            Some(p3) if (-3i8 > 0i8) => {}
            Some(p4) => {}
            None => {
                'l7: for i6 in 0x8u64..8u64 {
                    if (51i32 != i32::MIN) {
                        if (!(0x48u16 >= 59)) {
                            continue 'l7;
                        }
                        if (v1 == Some(v2)) {
                            break 'l7;
                        }
                        match i6 {
                            0x84d7120ab06c0fb1u64..=15347822145611313179 => {}
                            0u64 | 16373140463012113557 => {
                                println!("f2 | {:#X} | {:?}", i6, v1);
                                let v9: f32 = (if true { 460875.578f32 } else { (match v1 { Some(p10) if (15934i16 >= -17515) => 17.239f32, Some(p11) if (-272_206_146isize <= 0x4f7f8aae) => -6.464f32, None => 678174.289f32, Some(p12) => 9.198f32, _ => -675762.43f32 }) });
                            }
                            w8 => {
                                let v14: u64 = (43 ^ (63u8 as u64));
                            }
                        }
                    } else if (51i64 > -3178068282017264570) {
                        let v15: isize = (!((0x26 & 1073741823) + ((!0x33isize) & 1073741823)));
                        let v16: i16 = (-(-1 >> 1));
                    } else {
                        let mut v17: i8 = (if false { 34i8 } else { 47i8 });
                        let mut v18: bool = ((42i32 > (if false { 451603198i32 } else { -682107330i32 })) ^ ((v2 * 63.202f64) <= v2));
                        let v19: Result<(u32,), u8> = Ok((47u32,));
                    }
                    match (((i6 & 2147483647) * (i6 & 2147483647)) / (63u64 | 1)) {
                        p20 @ 93..=15081639777083019823 => {}
                        0..0x1 => {
                            let v22: f64 = ((-43.830 + v2) + 5.6e135);
                            let mut v23: [u16; 3] = [21220u16, 28246u16, 24804u16];
                        }
                        w21 => {
                            let v24: u64 = (i6 & (match v1 { None => w21, Some(p25) if true => i6, _ if (true != false) => i6, Some(p26) => w21, Some(p27) if (2_834_502_557usize >= 1073741823) => w21, w28 => i6 }));
                        }
                    }
                }
            }
            _ => {
                let mut v29 = (0i16 > -15093);
                let Some(p30) = v1 else { return Some(E1::V0(-58, 98, v2)); };
            }
        }
    } else {
        let v31: u32 = 0x9b8bf734;
    }
    match v1 {
        _ => {}
    }
    let v32: E0 = (if ((1335489657261431324u64 <= 8796093022208) != (!false)) { (match v1 { None => E0::V0, Some(p33) => E0::V0, None => E0::V0, None => E0::V0, Some(p34) if (p34 != 55.291) => E0::V0, w35 => E0::V0 }) } else { E0::V0 });
    let mut v36: u32 = 1287214244;
    let mut v37: i32 = sub_i32(((-(66i32 >> 1)) & (false as i32)), 17i32);
    print!("f2 | {:X} | {:#x}\n", v37, ((89u8 | 128) - (0b10101001u8 & 127)));
    println!("f2, {:?}, {:_<7}, {:3}, {:?}", v32, v36, true, v32);
    v37 >>= ((v36 | 67u32) & 31);
    let v38: i32 = (match v1 { Some(p39) => ((v37 & 1073741823) - (v37 & 1073741823)), None => v37, Some(p40) => (match v1 { _ => -5i32 }), None => 2i32, _ => -13i32 });
    let v42: Option<Result<usize, u8>> = None;
    let v43: ((i32, i64, bool),) = ((v38, -5179028607994506425i64, true),);
    Some(E1::V2)
}

fn f4(a0: u64, mut a1: Option<f32>, a2: S0) -> bool {
    let mut v1: S1 = S1 { f0: a2, f1: (1668775720u32, 24u32), f2: Err(126u8), f3: -26041, f4: 96u32 };
    for i2 in 1u32..=6 {
        let mut v3: u16 = { let b4: u16 = ((0b1011010usize % (8191usize | 1)) as u16); (b4 ^ 16u16) };
        if (a2 != S0 { f0: true, f1: v1.f0.f2, f2: a2.f1 }) {
            return v1.f0.f0;
        }
        v1.f0.f0 = v1.f0.f0;
        for i5 in 3i32..3i32 {
            for i6 in 18i32..19i32 {
                let mut v7: f64 = (-61.492 + 1.7e-189);
                v1.f1.0 = add_u32(v1.f1.0, ((i2 % i2) | v1.f1.0));
                v3 /= ((((v3 & 32_767) + (v3 & 32_767)) & v3) | 1);
                let v8: u16 = ((((v3 | 32768) - (v3 & 32767u16)) & 127) * ((((0xd & 32767) + (v3 & 32767)) << ((v1.f0.f2 | i5) & 15)) & 127));
            }
        }
    }
    print!("f4, {:+1}\n", a0);
    let mut v9: bool = (((match a0 { 0b0u64..16 => true, _ => false }) & (-17.262f32 > -70.207)) ^ ((-1_061_401_067isize as f64) != 3.93e74));
    let mut k10: u32 = 0;
    while k10 < 4 {
        k10 += 1;
        match a1 {
            Some(_) => {
                for i13 in -78i8..=-77 {
                    let v14: E1 = E1::V1 { x0: 38, x1: a2.f2 };
                }
                let v15: u32 = k10;
            }
            Some(_) if (false || v9) => {
                let mut v16: usize = (268435456 & (35 / ((1_140_435_556_166_039_755i64 as usize) | 1)));
            }
            Some(p11) if (a1 != a1) => {
                v1.f0.f1 = { let b17: i32 = ((match a1 { None if (v9 != v1.f0.f0) => v1.f0.f2, _ => v1.f0.f2 }) | 262144i32); (b17 ^ (!((v1.f0.f1 & 1073741823) + (v1.f0.f2 & 1073741823)))) };
            }
            None => {
                if let None = a1 {
                    if ((v1.f1.1 <= k10) ^ ((v1.f0.f0 <= false) == (match a1 { Some(_) => true, _ => false }))) {
                        let v20: bool = true;
                        if ((288465.2681f64 * -13.377f64) > (4.81e80 + -762916.0)) {
                            return true;
                        }
                    } else {
                        if (0x39usize > (4294967295usize << (23u8 & 31))) {
                            let v21: u64 = (5824612411828109750 & 0);
                            if v9 {
                                if let Some(p22) = a1 {
                                    if ((23usize ^ 2147483648usize) >= 3465958678) {
                                        break;
                                    }
                                    v1.f0.f1 = (((if false { k10 } else { v1.f1.1 }) as i32) ^ ((a2.f1 & 32_767) * ((match v9 { true => a2.f1, false => a2.f1 }) & 32767)));
                                }
                                match k10 {
                                    4 => {}
                                    0b101u32 => {}
                                    6u32 => {
                                        println!("f4, {}, {:e}", v1.f0.f2, k10);
                                        let v23: isize = 262_144;
                                    }
                                    7 => {}
                                    8u32 => {
                                        let v24: f32 = ((108u8 as f32) - 418272.2012f32);
                                        v1.f3 ^= (0.5f64 as i16);
                                    }
                                    9 => {
                                        match v21 {
                                            4 => {
                                                let mut v25: u8 = (1u8 / ((63_008u16 as u8) | 1));
                                                let v26: u16 = (81 << (v1.f3 & 15));
                                            }
                                            5 => {}
                                            6 => {
                                                let v27: usize = (45016u16 as usize);
                                            }
                                            7 => {
                                                println!("f4 | {:#<10} | {} | {} | {}", k10, k10, 46usize, v9);
                                            }
                                            8 => {
                                                let v28: i32 = (((v1.f0.f1 >> (((v1.f1.0 & 32767) * (0x35u32 & 32767)) & 31)) & 1_073_741_823) - ((match v21 { 18446744073709551615 => v1.f0.f1, 0..20u64 => 58i32, _ => a2.f1 }) & 0x3fffffff));
                                                if (v9 || ((-4341361168253604545i64 <= -2i64) | (-20i8 < 0x46))) {
                                                    match true {
                                                        true => {}
                                                        false => {}
                                                    }
                                                    if ((((37u8 & 7) * (158u8 & 7u8)) ^ 184u8) >= (0x2e % (239 | 1))) {
                                                        match k10 {
                                                            40..=4294967294 => {
                                                                let v32: u64 = ((((-11i8 as u64) & 9223372036854775807) + (a0 & 9223372036854775807)) / (((v21 & 2_147_483_647) * (((v21 & 2147483647) * (a0 & 2147483647)) & 2147483647)) | 1));
                                                                print!("f4 {} {:0>4.3} {} {:?}\n", (v1.f3 % (((-(v1.f3 >> 1)) & 16383) + 1)), ((9.43e-29f32 + -22.405f32) + (5.8e0f32 - 51.107f32)), -5016645731515508776i64, a1);
                                                            }
                                                            p30 @ 77..=220458049 => {
                                                                let v33: &'static str = "back\\slash";
                                                            }
                                                            0xa..=25u32 => {
                                                                let mut v34: u64 = ((a0 & 2147483647) * (v21 & 2147483647));
                                                                v1.f0.f1 = (v1.f0.f1 % ((-11 & 1_073_741_823) + 1));
                                                            }
                                                            975_416_558 if (102586.9176f64 == -559399.0) => {
                                                                match a0 {
                                                                    p35 @ 5984968763667719901..=15781050436718784379 => {}
                                                                    _ => {}
                                                                }
                                                                let v37: u32 = (((!a2.f0) != (45u16 <= 53359u16)) as u32);
                                                            }
                                                            w31 => {
                                                                let v38 = E0::V0;
                                                            }
                                                        }
                                                        let v39: u64 = a0;
                                                        if (0b0i64 >= 1995643399513212041i64) {
                                                            continue;
                                                        }
                                                    } else {
                                                        let mut v40: u16 = ((32 | 0x8000) - (0x2001 & 32767u16));
                                                    }
                                                }
                                            }
                                            9 => {
                                                print!("f4 {}\n", (2_289_966_146_486_275_178i64 >> ((v1.f3 % ((v1.f3 & 16383i16) + 1)) & 63)));
                                                let v41: u64 = ((((a0 & 2147483647) * (v21 & 2147483647)) << (0xaa7ce4c7usize & 63)) & (12028984372290583553u64 >> (a2.f1 & 63)));
                                            }
                                            10 => {
                                                if let Some(p42) = a1 {
                                                    if (v1.f0.f1 == v1.f0.f2) {
                                                        return v9;
                                                    }
                                                    let mut v43: f64 = (254656.098116 + (-(-65536.0)));
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                    10 => {}
                                    _ => {}
                                }
                            }
                        } else {
                        }
                    }
                }
            }
            _ => {}
        }
    }
    (((14i64 & 2147483647) * (14i64 & 2147483647)) >= (match k10 { 10..=1_005_387_601 => 9223372036854775806i64, 3029013568 => 16777215i64, _ => -17i64 }))
}

impl S0 {
    fn f1(self, a0: char, a1: u16, mut a2: Option<E1>, a3: u32, a4: &mut [Option<i64>; 4]) -> Option<Option<i32>> {
        let v1: E1 = E1::V1 { x0: 2_251_664_616usize, x1: self.f1 };
        match v1 {
            E1::V3 if (85i32 <= self.f1) => {}
            E1::V3 => {}
            w2 => {}
        }
        let v3: i32 = self.f1;
        Some(None)
    }
}

impl S1 {
    fn f5(&mut self, mut a0: i32, a1: i64, a2: f64) -> u32 {
        print!("f5 {:?} {:05}\n", self, a1);
        let mut v1 = sub_i32(0i32, self.f0.f1);
        self.f0.f2 = self.f0.f1;
        let v2: i32 = (a0 << (244u8 & 31));
        'l4: for i3 in 3u32..9 {
            let v5: u64 = (a2 as u64);
            self.f3 = (self.f3 ^ (match a0 { -1972358967i32..=1_055_705_925 => (*self).f3, 46..=1_845_313_642 => self.f3, _ => self.f3 }));
        }
        for i7 in 2u8..=4u8 {
            self.f0.f1 = (if self.f0.f0 { v1 } else { (((60i32 / v2) & 1073741823) - (a0 & 0x3fffffff)) });
        }
        'l9: for i8 in -127i8..-125 {
            let mut v10: S0 = self.f0;
            let mut v11: &'static str = "a";
            let v12: i64 = f0(self.f3, E1::V4, &[*self], self.f0, &50.419f32, &mut v11);
        }
        (((match v2 { 1828776876 => self.f1.0, p13 => self.f4 }) | 2_147_483_648) - ((match v2 { -81_935_738 | 7 | 0x21i32 | 63i32 => self.f1.1, -1533019218..=-8 => 11u32, p14 => 1534643156u32 }) & 2147483647))
    }
}

impl S2 {
    fn f3(&mut self) -> [u32; 3] {
        let mut v1: f64 = (if (!(-19i64 < -17)) { self.f1 } else { (self.f1 * 33.489f64) });
        'l3: for i2 in 8u64..=11u64 {
            let v4: u64 = (83u64 ^ i2);
        }
        let v5: u32 = ((52 & 32767) * ((((524_287u32 % (4168616942 | 1)) & 0x7fff) * ({ let b6: u32 = 98u32; (b6 ^ 3208157715u32) } & 32767)) & 32767));
        match self.f2.0 {
            p7 @ 0..=87 => {
                let mut v10: u32 = (v5 >> ((!29i64) & 31));
            }
            p8 if (false >= false) => {
                let v11: i64 = 0x38;
                let v12: i32 = (if ((10_687i16 & 256i16) == 0) { self.f2.1 } else { self.f2.1 });
            }
            p9 => {
                (*self).f2.1 = ((((-15 / ((self.f0 & 1073741823) + 1)) & 1073741823) - ((*self).f2.1 & 1073741823)) | ((((self.f2.1 & 1073741823) + (self.f0 & 1073741823)) & 1073741823) + (self.f2.1 & 1073741823)));
            }
        }
        match v5 {
            2788893011 if (false & false) => {
                if (match v5 { _ => true, _ => false }) {
                    return [1u32; 3];
                }
            }
            13u32 if (56u64 == 91) => {
                if ({ let b14: i32 = -4i32; (b14 ^ (-(self.f2.1 >> 1))) } != ((self.f0 ^ self.f0) << (2i8 & 31))) {
                    self.f2.0 = ((if (true && true) { (*self).f2.0 } else { (*self).f2.0 }) << (0i16 & 15));
                    println!("f3 {v1:12.3e} {}", v5);
                    let mut k15: u32 = 0;
                    'l16: while k15 < 6 {
                        k15 += 1;
                        let mut v17: i16 = (((-8 & 16_383) - (-12i16 & 16383)) & -19);
                        match k15 {
                            65524..65535 => {
                                let v21: i8 = ((('"' as i8) & 63i8) - (119 & 63));
                                let mut v22 = (if ((self.f2.0 >= self.f2.0) ^ (true & false)) { E1::V4 } else { E1::V1 { x0: 72usize, x1: (*self).f0 } });
                            }
                            0..=0x5 => {}
                            p18 @ 9..=4274203393 => {
                                if true {
                                    match v17 {
                                        -28605 | 37 => {
                                            println!("f3 {:?} {:?} {:?}", self, *self, v17);
                                            let v24: f64 = v1;
                                        }
                                        0b101101 => {}
                                        w23 => {}
                                    }
                                } else if false {
                                    let v25: i64 = (-19 ^ 8301194247932299223);
                                    let t26: S2 = *self;
                                    println!("f3{:?}", t26);
                                }
                                let mut v27: i64 = (0x1d ^ 59);
                            }
                            p19 @ 73..=94 => {
                                let mut v28: i32 = { let b29: i32 = self.f2.1; (b29 ^ ((match v17 { -1 => 268435455i32, _ => (*self).f2.1 }) | (*self).f2.1)) };
                                let v31: u16 = self.f2.0;
                            }
                            1247985986 if (true < false) => {
                                v17 = (v17 & v17);
                                if (k15 < (k15 | v5)) {
                                    continue 'l16;
                                }
                            }
                            w20 => {}
                        }
                        if ((*self).f2.1 >= (((!self.f2.1) & 1_073_741_823) - ((*self).f2.1 & 1_073_741_823))) {
                            print!("f3 {} {}\n", k15, (88usize >> (v17 & 31)));
                            let mut v32: i32 = self.f0;
                            let v33: i32 = ((*self).f2.1 >> (3955410051582845072i64 & 31));
                        }
                        let mut v34 = '\0';
                    }
                }
            }
            2048084216u32..2048084244 => {
                if ('_' != '\u{e9}') {
                    if ((-2143313431i32 ^ (*self).f2.1) <= { let b35: i32 = (*self).f2.1; (b35 ^ (*self).f0) }) {
                        panic!("boom 59");
                    }
                    let mut v36: i32 = (!((((self.f0 & 32767) * (self.f2.1 & 32767)) & 32767) * (0i32 & 32767i32)));
                    let mut k37: u32 = 0;
                    while k37 < 4 {
                        k37 += 1;
                        match v36 {
                            -1137217264 | 0x10i32 if (self.f1 > v1) => {
                                let v39: isize = { let b40: isize = (16777217isize ^ ((-848425404isize & 1073741823) + (1168749729isize & 1073741823))); (b40 ^ -924613331isize) };
                            }
                            -163500355..-163500332 if (self.f2.0 < self.f2.0) => {}
                            w38 => {
                                match v5 {
                                    4 => {
                                        let mut v43: u8 = (((64 & 127u8) + (114 & 127)) & 43);
                                        let v44 = *self;
                                    }
                                    5u32 => {}
                                    0x6 => {}
                                    7 => {
                                        v36 = (match w38 { -1_127_874_225 | -776360257 | -298_933_988i32 => (false as i32), p45 @ 2147483647..=2147483647 if (6.57e-64f64 > v1) => (27666i16 as i32), p46 @ 0..=18 => 480804517i32, _ => v36 });
                                        let mut v48: u64 = 92;
                                    }
                                    8 => {
                                        let v49: usize = (4294967294 / (22 | 1));
                                    }
                                    0x9 => {}
                                    10u32 => {}
                                    11 => {
                                        let mut v50 = E0::V0;
                                    }
                                    12u32 => {}
                                    13 => {
                                        match k37 {
                                            3 => {
                                                let v51: f64 = 16777217.0;
                                            }
                                            4u32 => {
                                                let mut v52: i32 = ((*self).f2.1 ^ (v36 << ((-(2_147_483_647i32 >> 1)) & 31)));
                                                let mut v53: S2 = *self;
                                            }
                                            0x5 => {}
                                            0x6 => {
                                                if false {
                                                    continue;
                                                }
                                            }
                                            7 => {
                                                let mut v54: u64 = (if ((83u32 > k37) == (-72658.3701f32 < 0.699f32)) { 71u64 } else { { let b55: u64 = 4063961889779388431u64; (b55 ^ 3_086_189_275_498_160_981u64) } });
                                                println!("f3{:*<9.1}", v1);
                                            }
                                            8 => {
                                                if true {
                                                    break;
                                                }
                                            }
                                            9 => {
                                                let mut v56: S2 = *self;
                                                let t57: S2 = *self;
                                                println!("f3 | {v36:e} | {:?}", t57);
                                            }
                                            _ => {
                                                let mut v58: (S1, [i16; 3]) = (S1 { f0: S0 { f0: true, f1: (*self).f2.1, f2: -583467911 }, f1: (v5, v5), f2: Ok(k37), f3: -28314, f4: 2098205893 }, [0x1di16; 3]);
                                            }
                                        }
                                    }
                                    _ => {
                                        assert!((v36 > 711_093_035), "assertion 28");
                                        let mut v59: char = '9';
                                    }
                                }
                            }
                        }
                    }
                } else {
                }
            }
            w13 => {}
        }
        [v5; 3]
    }

    fn f6(self, a0: &S0) {
        let v1 = (if a0.f0 { ((32766i16 | -1980i16) as f64) } else { self.f1 });
        let mut v2: u8 = ((16 & 127) + (127 & 127));
        let mut v3: i8 = (((!45) & 7) * (((63i8 & 7) * (-1 & 7i8)) & 7));
        v3 = (if (35u16 <= ((self.f2.0 | 32768) - (self.f2.0 & 32767))) { (v3 ^ 91i8) } else { (if ('9' < '\u{10ffff}') { v3 } else { (-(v3 >> 1)) }) });
        let mut v4: u16 = (match v2 { 0..85 => self.f2.0, 46 => 13_548u16, 0..182 if (513u64 != 0x42) => 19314u16, _ => self.f2.0 });
        let v6: i8 = (match v2 { 237 => ((v3 & 63) - (v3 & 63)), 149 if (true == a0.f0) => v3, 0..147 => (2i8 % ((v3 & 63) + 1)), 109..142 => (!v3), _ => v3 });
    }
}

fn main() {
    let mut m1: [S1; 2] = [S1 { f0: S0 { f0: true, f1: 865_688_422, f2: 7i32 }, f1: (3u32, 19u32), f2: Ok(0xb2b00cf9u32), f3: 16383, f4: 759_068_045 }; 2];
    let mut m2: f32 = -2.5e3f32;
    let mut m3: &'static str = "back\\slash";
    let r4: i64 = f0(m1[1].f3, E1::V3, &m1[1..=1], S0 { f0: m1[0].f0.f0, f1: m1[1].f0.f1, f2: m1[1].f0.f2 }, &m2, &mut m3);
    println!("f0 -> {:04}", r4);
    let mut m5: [S1; 5] = [m1[(r4 as usize) % 2], m1[(r4 as usize) % 2], S1 { f0: S0 { f0: m1[0].f0.f0, f1: m1[(r4 as usize) % 2].f0.f2, f2: m1[(r4 as usize) % 2].f0.f1 }, f1: m1[(r4 as usize) % 2].f1, f2: m1[(r4 as usize) % 2].f2, f3: 0b101111111000000, f4: m1[(r4 as usize) % 2].f4 }, m1[(r4 as usize) % 2], m1[(r4 as usize) % 2]];
    let mut m6: f32 = m2;
    let mut m7: &'static str = m3;
    let r8: i64 = f0(m5[(r4 as usize) % 5].f3, E1::V0(12i8, m5[(r4 as usize) % 5].f0.f2, -2.5e3), &m5[0..1], m1[1].f0, &m6, &mut m3);
    println!("f0 -> {:?}", r8);
    let mut v9: i16 = ((16758 & 127) * (m5[(r8 as usize) % 5].f3 & 127));
    let mut m10: [Option<i64>; 4] = [Some(i64::MIN), None, Some(1624928542185561329i64), None];
    let r11: Option<Option<i32>> = m5[(r8 as usize) % 5].f0.f1((if m5[(r8 as usize) % 5].f0.f0 { '\'' } else { '0' }), 50, Some(E1::V1 { x0: 3_276_019_516, x1: m1[(r4 as usize) % 2].f0.f1 }), m5[(v9 as usize) % 5].f1.1, &mut m10);
    println!("f1 -> {:?}", r11);
    let mut m12: [Option<i64>; 4] = [m10[(v9 as usize) % 4]; 4];
    let r13: Option<Option<i32>> = (S0 { f0: m5[(v9 as usize) % 5].f0.f0, f1: m5[(r4 as usize) % 5].f0.f2, f2: 1220615920i32 }).f1('Q', 78, None, 1_150_030_698, &mut m10);
    println!("f1 -> {:?}", r13);
    let r14: Option<E1> = f2();
    println!("f2 -> {:?}", r14);
    let mut m15: S2 = S2 { f0: m1[(r4 as usize) % 2].f0.f2, f1: 3.917, f2: (9u16, m1[(r8 as usize) % 2].f0.f1) };
    let r16: [u32; 3] = m15.f3();
    println!("f3 -> {:?}", r16);
    let r17: bool = f4(27, Some(m2), (if m5[(v9 as usize) % 5].f0.f0 { S0 { f0: m5[(v9 as usize) % 5].f0.f0, f1: -26603175, f2: -1315824554 } } else { m1[(r8 as usize) % 2].f0 }));
    println!("f4 -> {}", r17);
    let r18: bool = f4(14080603820959063529, Some(m2), m5[(v9 as usize) % 5].f0);
    println!("f4 -> {:#<12}", r18);
    println!("main {:?}", r14);
    let mut m19: S1 = S1 { f0: m5[(v9 as usize) % 5].f0, f1: m5[(r8 as usize) % 5].f1, f2: m5[4].f2, f3: m1[(r4 as usize) % 2].f3, f4: m5[(v9 as usize) % 5].f1.1 };
    let r20: u32 = m19.f5(1_919_737_919, r4, (-82.604 / m15.f1));
    println!("f5 -> {:011}", r20);
    let mut m21: S1 = S1 { f0: m1[(v9 as usize) % 2].f0, f1: m5[2].f1, f2: m5[(v9 as usize) % 5].f2, f3: v9, f4: 487_890_460 };
    let r22: u32 = m19.f5(m1[(v9 as usize) % 2].f0.f1, r8, m15.f1);
    println!("f5 -> {:-^9}", r22);
    let mut m23: S0 = S0 { f0: m19.f0.f0, f1: m19.f0.f1, f2: m1[(r8 as usize) % 2].f0.f2 };
    m15.f6(&m23);
    let mut v24: u64 = 62;
}
