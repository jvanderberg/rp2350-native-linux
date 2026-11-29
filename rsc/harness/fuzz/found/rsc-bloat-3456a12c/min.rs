#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct S3(Option<u8>, usize, [u64; 5], Pair<bool>, f64);
struct D0 {
    id: u32,
    v: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
struct Pair<T> {
    a: T,
    b: T,
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}
fn first<T: Copy>(xs: &[T], d: T) -> T {
    if xs.is_empty() { d } else { xs[0] }
}
trait Val {
    fn val(&self) -> i64;
}
impl<T: Val> Val for &T {
    fn val(&self) -> i64 {
        (**self).val() + 7
    }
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
impl Val for i64 {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
    }
}
impl Make for isize {
    fn make(n: u32) -> isize {
        n as isize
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
use std::cmp::Ordering;
fn largest<T: PartialOrd + Copy>(a: T, b: T) -> T {
    if a > b { a } else { b }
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
const C0: i32 = 80;
static G1: [i64; 13] = [-8509557213086312964i64; 13];
const C2: [u64; 7] = [9907062869100432531u64, 7_206_981_684_084_809_113u64, 14305583902745732863u64, 2_313_563_465_115_658_080u64, 1u64, u64::MAX, 73u64];
impl S3 {
    const K3: i8 = 94;
}
fn add_i16(a: i16, b: i16) -> i16 {
    if (b > 0 && a > i16::MAX - b) || (b < 0 && a < i16::MIN - b) { a } else { a + b }
}
fn mul_isize(a: isize, b: isize) -> isize {
    let p = a as i64 * b as i64;
    if p > isize::MAX as i64 || p < isize::MIN as i64 { a } else { a * b }
}
impl S3 {
    fn f0(self, mut a0: Option<D0>, a1: &mut u32, mut a2: u32, a3: &u16, a4: &[Option<usize>; 6]) -> u32 {
        let mut k1: u32 = 0;
        let mut k10: u32 = 0;
        let v11: f32 = loop {
            k10 += 1;
            if k10 > 3 {
                break 8.164f32;
            }
        };
        let mut v15: i32 = C0;
        let mut v16: D0 = D0 { id: 1, v: (k1 <= k1) };
        let mut v17: u64 = ((self.2[(S3::K3 as usize) % 5] / 11u64) ^ 77u64 ^ pick(((match k10 { 9 | 0x1a | 64 | 89 if (std::cmp::max(add_i16(-12761i16, 25i16), pick((pick(self.3.a, -1587825051i32, v15) != C0), -9664i16, pick((v16.v > true), 32766i16, 2i16))) <= ((if (false == self.3.a) { -9445i16 } else { 49i16 }) / (pick((-6988i16 <= 13_088), <i16 as Make>::make(a2), (21373i16 << (24i8 & 15))) + 1))) => { let b20: usize = self.1; (b20 ^ self.1) }, w19 => ((6usize | 2147483648) - (self.1 & 2147483647)) }) <= ('b21: { if (C0.partial_cmp(&v15) != Some(Ordering::Less)) { break 'b21 (pick(false, -4922362260694627368i64, G1[(a2 as usize) % 13]) as usize); } 33usize })), C2[0], 45u64) ^ (first(&C2[..], 15_565_323_015_334_970_026u64) ^ C2[(C0 as usize) % 7]) ^ self.2[(a2 as usize) % 5] ^ (C2[(k1 as usize) % 7] & 0x7fffffffffffffff) ^ 4062031003449011107u64 ^ first(&C2[..], (C2[0] | 9223372036854775808)) ^ (self.2[4] & first(&C2[..], { let b24: u64 = (self.2[(k1 as usize) % 5] & C2[(S3::K3 as usize) % 7]); (b24 ^ C2[(a2 as usize) % 7]) })) ^ (self.2[(C0 as usize) % 5] % (C2[(v15 as usize) % 7] | 1)));
        let v29: u8 = (match a2 { p30 @ 0x14u32..=97 if (S3::K3 != S3::K3) => 19u8, p31 @ 25..=51 => (123u8).max(0b11010u8), 0..3223490641 => (((pick((largest(v11, v11) < (self.4 as f32)), ((21u8 | 128) - (17u8 & 127)), 249u8) >> (91isize & 7)) & 127) + ((<u8 as Make>::make(a2) ^ ((13u8 & 127) + (((v17 & 11457320737290850639u64) as u8) & 127))) & 127u8)), _ => (0b1001111u8 ^ (13u8 | 61u8)) });
        let mut o33: Option<u32> = Some(2);
        while let Some(n34) = o33 {
            o33 = if n34 == 0 { None } else { Some(n34 - 1) };
            match v17 {
                0b1000110u64..=1490197275800645550 if (!(C0 > (C0 << (('b36: { if v16.v { break 'b36 i8::make(a2); } 29i8 }) & 31)))) => {
                    match n34 {
                        2147483648 | 0xc225501e | 3_615_797_571 => {
                            match n34 {
                                58 if ((a2 % 8192u32) == 0) => {
                                    let mut v57: [u8; 576] = (if (C0 > (((pick::<i32>(((n34.cmp(&n34) == Ordering::Equal) && self.3.a), (0x45d02ffdi32 >> (-1985951165isize & 31)), (0b1001011000011001010010101110111i32 ^ ((C0 & 32767) * (C0 & 32_767i32)))) / ((((v15 & 1_073_741_823) - (((v15 % ((v15 & 1073741823) + 1)) % ((C0 & 1_073_741_823) + 1)) & 1073741823)) & 1_073_741_823) + 1)) & 32767) * (-1_814_321_241i32 & 32767))) { pick((PartialEq::ne(&G1, &G1) | (74i16 > (((15i16 | -28740) & 16_383) - (0 & 16383i16)))), [v29; 576], [v29; 576]) } else { [((v29 | 128) - (v29 & 127)); 576] });
                                }
                                w41 => {}
                            }
                        }
                        w39 => {}
                    }
                }
                w37 => {
                }
            }
            match &C2[..] {
                [r72 @ ..] => {
                    let v75: [[isize; 6]; 1] = (if v16.v { [[(<isize as Make>::make(*a1) << (S3::K3 & 31)), (conv_err((((v11 as i32) & 32767) * (C0 & 32767))) as isize), ('b76: { if ((&a2).val() <= Val::val(&a3)) { break 'b76 { let b77: isize = (isize::default() >> (*a1 & 31)); (b77 ^ 89isize) }; } ('b78: { if (less(&a2, &v16.id) & (match C0 { -31i32 | 83 | 90 => true, _ => false })) { break 'b78 ((2_142_449_507isize & 1_073_741_823) - (-1024isize & 1073741823)); } ('b79: { if G1.cmp(&G1).is_le() { break 'b79 2147483647isize; } 41isize }) }) }), (-((-(std::cmp::min(0isize, 87isize) >> 1)) >> 1)), ((202_967_098isize & 32767) * (pick((((v15 & 1_073_741_823) - (4096i32 & 1073741823)) < v15), 67isize, 47isize) & 32767)), (-1824468597isize ^ (1isize ^ -13isize))]] } else { (match n34 { 0x0..0xf4295cf8u32 => [pick(((!(match S3::K3 { i8::MIN..1 => true, _ => false })) ^ (((G1[(v15 as usize) % 13] / 2199023255552i64) % 0x9i64) != 0)), pick::<[isize; 6]>(((!false) != (v11 < v11)), [(-8isize).max(((((-9isize & 0b111111111111111111111111111111) - (pick(self.3.a, 1_574_989_224isize, 16_777_215isize) & 0b111111111111111111111111111111)) & 1073741823) - (isize::from(S3::K3) & 1073741823))), <isize as Make>::make(a2), (-1_762_769_295isize).clamp(-2147483648isize, 564993621isize), 0x483f74e2isize, -2_147_483_647isize, -134217728isize], [-383_113_590isize, 129isize, 0x13526000isize, (C0 as isize), 30isize, (!0x75cedf40isize)]), [(67isize % (((2_147_483_646isize ^ pick((false > true), mul_isize(-400368337isize, 48isize), 0x7fffffffisize)) & 1073741823) + 1)), (<isize as Make>::make(a2) & 1281651702isize), -1900348454isize, ((2_147_483_647isize & 32767) * (517584087isize & 32767isize)), pick::<isize>((order(&v15, &<i32 as Make>::make(a2)) > 0), isize::make(*a1), 695_498_902isize), (((((494254341isize & 1073741823) + (-938714439isize & 0b111111111111111111111111111111)) | 642_562_631isize) & 32767) * (99isize & 32767))])], 0b110111u32 if (pick((((v15 as u64) | C2[(v29 as usize) % 7]) >= v17), (G1[(S3::K3 as usize) % 13] == G1[(v17 as usize) % 13]), (((*a3 & 32767) + (*a3 & 32_767)) <= *a3)) == self.3.b) => [[30isize, -290278644isize, -9isize, ((((-(39isize >> 1)) & (0b10010isize ^ 521498396isize)) & 1073741823) - ((*a3 as isize) & 1073741823)), <isize as Make>::make(*a1), (if (!(!PartialEq::ne(&self, &self))) { 61isize } else { ('b82: { if (-20155i16 >= <i16 as Make>::make(a2)) { break 'b82 ((65536isize & 1073741823) - ((-1261082864isize >> (v29 & 31)) & 1073741823)); } ((-129isize >> 1) % -1isize) }) })]], p80 if ((self.1 % 262144usize) != 0) => [[-19isize; 6]; 1], w81 => pick::<[[isize; 6]; 1]>(w81.partial_cmp(&14647788u32).is_none(), (if (v15.partial_cmp(&(C0 | v15)) == Some(Ordering::Equal)) { [pick::<[isize; 6]>(n34.cmp(&(0u32 & a2)).is_eq(), pick((C0 < i32::make(a2)), ('b83: { if ((S3::K3 % -2i8) == 0) { break 'b83 pick(self.3.b, [<isize as Make>::make(a2); 6], [(<isize as Make>::make(a2) ^ ('b84: { if (((v29 % 128u8) == 0) & (40u8 < v29)) { break 'b84 -15isize; } -14isize })); 6]); } [pick((pick::<bool>((C2[(w81 as usize) % 7] != self.2[(w81 as usize) % 5]), v16.v, v16.v) <= (G1 != G1)), 40isize, -924923366isize), pick(((order(&n34, &a2) > 0) != false), (match v29 { _ if (self.3.a >= self.3.b) => 702_720_446isize, p85 @ 0x8c..=192 => 1_161_667_028isize, p86 => 1133382109isize }), ((0xbisize & 1073741823) - ((((409546344isize & 1073741823) + (-9isize & 1073741823)) % 0x4000000isize) & 1_073_741_823))), (isize::make(*a1) % ((pick::<isize>(((10u64 & self.2[(v29 as usize) % 5]) == 59), 80isize, -1_061_021_197isize) & 1_073_741_823) + 1)), -1268498136isize, 615306016isize, ((-23563034isize & 1073741823) + ((-18isize | 0x20001isize) & 1073741823))] }), [('b87: { if (74i16 > ((9319i16 / 0xbi16) % 8i16)) { break 'b87 isize::make(*a1); } ((((251u8 & 7) * (v29 & 7)) as f32) as isize) }); 6]), [((if self.3.b { 98isize } else { pick((G1[(v29 as usize) % 13] > G1[4]), -741376324isize, 1isize) }) << (<u16 as From<u8>>::from(<u8 as Make>::make(*a1)) & 31)), -1033844521isize, 1375948761isize, ((2147483646isize & 32_767) * (<isize as Make>::make(a2) & 32767)), ((isize::from(14i8) & 1073741823) + ((v29 as isize) & 1073741823)), (match v29 { 63..=71 => (93isize << (<u16 as Make>::make(a2) & 31)), _ => 0x53isize })]); 1] } else { [[((<isize as Make>::make(*a1) << (S3::K3 & 31)) % ((((-2147483648isize & 1073741823) + (<isize as Make>::make(a2) & 1_073_741_823)) & 1073741823) + 1)); 6]] }), [pick::<[isize; 6]>(((*a1 % 0b1111111u32) == 0), [pick(((!(2929418831u32 > a2)) && (S3::K3 < S3::K3)), -1987631363isize, 1_634_008_219isize), (-963117954isize | 33isize), ((*a3 ^ { let b89: u16 = 13139u16; (b89 ^ *a3) }) as isize), (-511isize | 0x801isize), ((16isize & 32767) * (72isize & 32767)), 1_439_219_014isize], pick::<[isize; 6]>((!(w81 < k1)), [(-(pick(((G1[(k1 as usize) % 13] != G1[(n34 as usize) % 13]) == (G1 == G1)), -1_576_638_113isize, -131_071isize) >> 1)); 6], [-1044674160isize, ('\r' as isize), (if (v11 == v11) { ((-1051127045isize & 32767) * ((((63isize & 1_073_741_823) - (-1473835295isize & 1073741823isize)) << (self.1 & 31)) & 32767)) } else { -1_285_655_002isize }), { let b90: isize = (-681_323_741isize / 16777216isize); (b90 ^ -649655214isize) }, 16isize, -1152707949isize])); 1]) }) });
                    for i91 in 0..C2.len() {
                        match r72 {
                            [_, _, p119, p120] => {
                                match (-((if ((self.4 / 5.72e145f64) < self.4) { (match a2 { 2u32 => total(&G1[..]), 0..92 if ((!((i32::make(*a1) as u8) <= (v29 % 0x10u8))) == (match C0 { 18 => true, _ => false })) => G1[(n34 as usize) % 13], 82 => G1[(v17 as usize) % 13], w121 => (((0b101111u16 & 32767) + (*a3 & 32767)) as i64) }) } else { 3_471_763_566_323_205_211i64 }) >> 1)) {
                                    0x3 => {
                                        let v16: [i8; 611] = pick::<[i8; 611]>(((G1 == pick::<[i64; 13]>(((C2 > C2) != ((match i91 { 995753314..=2726070153 if (!((self.1 % 1073741824usize) != 0)) => self.4, _ => 49.992f64 }) > self.4)), pick((16526i16 < pick(v16.v, 0x18b2i16, -13i16)), G1, [G1[(n34 as usize) % 13]; 13]), G1)) & (0b1100000u32 > ((if (v15 < 4096) { n34 } else { ((a2 % 268435456u32) & (3u32 & n34)) }) | ('b124: { if (!((v75[(v15 as usize) % 1][(k10 as usize) % 6] % 33554432isize) == 0)) { break 'b124 pick((self.3.a == false), (1412223248u32 ^ n34), v16.id); } (*a1 ^ pick(false, 0u32, n34)) })))), [-36i8; 611], pick::<[i8; 611]>((('b125: { if (!self.3.a) { break 'b125 (pick::<isize>(((4i8 % 0x64i8) > 0), pick::<isize>(self.3.b, v75[0][(v17 as usize) % 6], v75[0][2]), v75[(a2 as usize) % 1][(S3::K3 as usize) % 6]) << (i91 & 31)); } (((v75[0][2] - (v75[(v17 as usize) % 1][2] | v75[(v17 as usize) % 1][(v29 as usize) % 6])) & 32767) * (((v75[(v29 as usize) % 1][(k10 as usize) % 6] & -2147483647isize) % (((v75[(n34 as usize) % 1][4] ^ v75[(n34 as usize) % 1][(C0 as usize) % 6]) & 1073741823) + 1)) & 32767)) }) != (v75[(v17 as usize) % 1][(v29 as usize) % 6] & v75[(n34 as usize) % 1][(v15 as usize) % 6])), [pick::<i8>((self.1 > i91), i8::from(self.3.a), (S3::K3 % i8::MIN)); 611], [39i8; 611]));
                                    }
                                    _ => {}
                                }
                            }
                            _ => {
                            }
                        }
                    }
                }
            }
        }
        (((match S3::K3 { -85..=4 => (*a1 + 513u32), _ => ((({ let b133: u32 = *a1; (b133 ^ (match (1 % -1i16) { 0 => v16.id, _ => *a1 })) } | k1) | 2147483648) - (a2 & 2147483647)) }) & 2147483647) + (u32::make(a2) & 2_147_483_647))
    }
}
fn main() {
}
