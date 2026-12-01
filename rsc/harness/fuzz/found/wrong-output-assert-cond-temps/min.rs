struct S0(Result<f32, i32>, [i8; 6]);
struct S1 {
    f0: Result<u8, u8>,
    f1: Option<usize>,
    f2: isize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum E1 {
    #[default] V1,
    V2 { x0: i32 },
    V3,
    V4,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum E4 {
    #[default] V0,
}
enum E5 {
    V0(i8, u16),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum K1 {
    #[default] V0,
    V1 = 901,
}
#[derive(Clone, PartialEq)]
struct D0 {
    id: u32,
    v: i8,
}
impl Drop for D0 {
    fn drop(&mut self) {
        println!("drop D0 {} {}", self.id, self.v);
    }
}
struct H0 {
    g0: Vec<i64>,
    g1: D0,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
struct Pair<T> {
    a: T,
    b: T,
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}
trait Make {
    fn make(n: u32) -> Self;
}
fn dup<T: Clone>(x: &T) -> T {
    x.clone()
}
impl Make for i8 {
    fn make(n: u32) -> i8 {
        n as i8
    }
}
impl Make for i32 {
    fn make(n: u32) -> i32 {
        n as i32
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
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C, a: A) -> C {
    g(f(a))
}
impl S0 {
    const K0: E1 = E1::V3;
}
fn f4(a0: E5, a1: H0, a2: &D0, a3: D0, a4: Option<usize>, mut a5: S1) -> bool {
    pick((((a3.id % 0x1000000u32) == 0) || true), (-32i8).is_positive(), ('\u{2028}'.to_digit(8) == Some(0)))
}
fn f5(a0: isize, a1: &mut Vec<usize>, a2: &mut [u16], mut a3: &'static str, a4: &mut [u32], a5: i32, a6: Pair<Option<bool>>, a7: &'static str, a8: Option<i16>, mut a9: Option<usize>) -> f32 {
    let mut v1: i8 = (((i8::make(a4[(a0 as usize) % a4.len()]) & 7) * (<i8 as Make>::make(a4[(a5 as usize) % a4.len()]) & 7)) / (((pick::<i8>((a7 != "hello"), -37i8, ((99i8).trailing_zeros() as i8)) % ((((((90 & 63) - (0x7c & 63)) & 63) - (<i8 as Make>::make(a4[(a0 as usize) % a4.len()]) & 63)) & 63) + 1)) & 63) + 1));
    if ('Σ'.to_digit(10) == Some(6)) {
    } else {
        assert!(f4(E5::V0(v1, pick(false, a2[(a5 as usize) % a2.len()], a2[(a5 as usize) % a2.len()])), H0 { g0: Vec::new(), g1: D0 { id: 9, v: v1 } }, &D0 { id: 11, v: ('0' as i8) }, D0 { id: 10, v: v1 }, call1(|c75| -> Option<usize> { Some(86usize) }, -95.679f32), S1 { f0: Ok(77u8), f1: a9, f2: pick(true, 2_147_483_646isize, a0) }));
    }
    (591274906i32 as f32)
}
fn main() {
    let mut v15: D0 = D0 { id: 12, v: 7i8 };
    let mut m19: S0 = S0(Err(-147315901i32), pick::<[i8; 6]>(true, [compose(|c20: usize| -> Option<i16> { Some(31062i16) }, |c21: Option<i16>| v15.v, 61usize), v15.v, v15.v, (v15.v).pow((v15.id) & 3), v15.v, pick(false, v15.v, v15.v)], [(match S0::K0 { E1::V2 { x0: _ } => v15.v, E1::V4 => v15.v, E1::V4 => 2i8, w22 => 127i8 }); 6]));
    let mut m23: &'static str = "hello";
    let mut m27: D0 = D0 { id: 13, v: pick(true, m19.1[3], <i8 as Make>::make(47132)) };
    let r34: bool = f4(E5::V0(-109, 69), H0 { g0: Vec::new(), g1: dup(&v15) }, &D0 { id: 14, v: 63 }, v15.clone(), call1(|c29| -> Option<usize> { call0(move || -> Option<usize> { Some(26usize) }) }, [26.738f64, 33.504f64, 7.77e4f64, 80.557f64, 519977.52091f64, call2(|c30, c31| c30, -785895.47747f64, Pair { a: 0x55i32, b: 95i32 })]), S1 { f0: call1(|c32: Option<f64>| -> Result<u8, u8> { Err(229u8) }, Some((|c33: Option<u32>| -> f64 { -824197.526f64 })(Some(1_700_297_762u32)))), f1: Some(4188047052usize), f2: 0xaisize });
    let mut m39: Vec<usize> = vec![((29usize).pow((0x2000001u32) & 3)).overflowing_add(808089364usize).0, ('b40: { if (50.858f64 <= -550956.2465) { break 'b40 62usize; } 3890937811usize })];
    let mut m41: [u16; 4] = [31u16; 4];
    let mut m42: [u32; 4] = [m27.id, pick::<u32>(r34, 459655132u32, v15.id), (m27.id).min(m27.id), pick(false, v15.id, 893850183u32)];
    let r49: f32 = f5((-(1060367245isize >> 1)), &mut m39, &mut m41[3..4], m23, &mut m42, ((-1743192781 & 32_767) * (compose(|c43: (i32, bool)| K1::V1, |c44| 32i32, (i32::make(13283), (r34 == r34))) & 32767)), pick((r34 <= r34), Pair { a: pick::<Option<bool>>(r34, Some(compose(|c45| E5::V0(compose(|c47| [v15.id, m27.id], |c48: [u32; 2]| v15.v, -7i8), 1), |c46| false, E4::V0)), None), b: None }, Pair { a: None, b: Some(r34) }), "back\\slash", Some(92i16), Some(pick(false, 86usize, 2833511449usize)));
}
