// fuzz seed 12000234 hazard 0.03
//@ run-args: 12 -7
//@ stdin: "x\r\n007\r\nß café\r\n0\r\n\r\n12 1e3\r\n"
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
struct S0 {
    f0: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum E0 {
    V0 { x0: i32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum E1 {
    #[default] V0,
    V1 { x0: i32, x1: u32 },
    V2,
    V3(u64),
    V4 { x0: i64, x1: i64, x2: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)]
enum E2 {
    #[default] V0,
    V1(i32),
    V2(i16, i32, f32),
    V3 { x0: u64, x1: i64, x2: i64 },
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
enum E3 {
    V0 { x0: bool, x1: u16 },
    V1(u8),
    V2(f32),
    V3(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum E4 {
    V0(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum E5 {
    V0 { x0: u16 },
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

fn dup<T: Clone>(x: &T) -> T {
    x.clone()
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
        self.f0.val()
    }
}

struct Tk {
    id: u32,
}

impl Drop for Tk {
    fn drop(&mut self) {
        println!("drop tk {}", self.id);
    }
}

struct Tw {
    a: Tk,
    b: Tk,
    n: u32,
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

fn call_mut<A: Copy, F: FnMut(A)>(mut f: F, a: A, n: u32) {
    for _ in 0..n {
        f(a);
    }
}

fn call_once<R, F: FnOnce() -> R>(f: F) -> R {
    f()
}

fn once1<A, R>(f: impl FnOnce(A) -> R, a: A) -> R {
    f(a)
}

fn by_ref<R, F: Fn() -> R>(f: &F) -> R {
    f()
}

fn by_mut<F: FnMut()>(f: &mut F) {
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
    let mut step = |x: T| acc = f(acc, x);
    for i in 0..xs.len() {
        step(xs[i]);
    }
    acc
}

fn evens(n: u32) -> impl Iterator<Item = u32> {
    (0..n).filter(|x| x % 2 == 0)
}

fn scaled<'a>(v: &'a [i32], k: i32) -> impl Iterator<Item = i32> + 'a {
    v.iter().map(move |x| x.wrapping_mul(k))
}

fn countdown(n: u8) -> impl Iterator<Item = u8> + Clone {
    (0..n).rev()
}

fn pp((a, b): (i32, i32), [c, d]: [u8; 2], &e: &u16) -> i64 {
    a as i64 * 3 + b as i64 - c as i64 * d as i64 + e as i64
}

#[cfg(target_os = "linux")]
fn cfg_os() -> u32 {
    1
}

#[cfg(not(target_os = "linux"))]
fn cfg_os() -> u32 {
    2
}

#[cfg(target_pointer_width = "32")]
const PW: u32 = 32;

#[cfg(not(target_pointer_width = "32"))]
const PW: u32 = 64;

#[cfg(any())]
fn gone() -> u32 {
    missing_fn()
}

#[cfg(all(target_arch = "arm", not(test)))]
fn cfg_arch() -> &'static str {
    "arm"
}

#[cfg(not(all(target_arch = "arm", not(test))))]
fn cfg_arch() -> &'static str {
    "other"
}

trait DyShape {
    fn area(&self) -> i64;
    fn name(&self) -> String {
        String::from("shape")
    }
    fn bump(&mut self, k: i64);
    fn twice(&self) -> i64
    where
        Self: Sized,
    {
        self.area() * 2
    }
}

trait DyTagged: DyShape {
    fn tag(&self) -> u32;
    fn both(&self) -> i64 {
        self.area() + self.tag() as i64
    }
}

struct DySq {
    s: i64,
}

struct DyRect {
    w: i64,
    h: i64,
}

struct DyDot;

struct DyLoud {
    id: u32,
    v: i64,
}

struct DyWr<T> {
    v: T,
}

impl DyShape for DySq {
    fn area(&self) -> i64 {
        self.s * self.s
    }
    fn bump(&mut self, k: i64) {
        self.s += k;
    }
}

impl DyShape for DyRect {
    fn area(&self) -> i64 {
        self.w * self.h
    }
    fn name(&self) -> String {
        format!("rect {}x{}", self.w, self.h)
    }
    fn bump(&mut self, k: i64) {
        self.w += k;
        self.h -= k;
    }
}

impl DyShape for DyDot {
    fn area(&self) -> i64 {
        0
    }
    fn name(&self) -> String {
        String::from("dot")
    }
    fn bump(&mut self, _k: i64) {}
}

impl DyShape for DyLoud {
    fn area(&self) -> i64 {
        self.v
    }
    fn bump(&mut self, k: i64) {
        self.v = self.v.wrapping_add(k);
    }
}

impl Drop for DyLoud {
    fn drop(&mut self) {
        println!("dy drop {} {}", self.id, self.v);
    }
}

impl<T: Copy + Into<i64>> DyShape for DyWr<T> {
    fn area(&self) -> i64 {
        self.v.into()
    }
    fn name(&self) -> String {
        format!("wr {}", self.area())
    }
    fn bump(&mut self, _k: i64) {}
}

impl DyTagged for DySq {
    fn tag(&self) -> u32 {
        7
    }
}

impl DyTagged for DyLoud {
    fn tag(&self) -> u32 {
        self.id
    }
}

fn dy_show(s: &dyn DyShape) -> String {
    format!("{} {}", s.name(), s.area())
}

fn dy_poke(s: &mut dyn DyShape, k: i64) -> i64 {
    s.bump(k);
    s.area()
}

fn dy_total(v: &[Box<dyn DyShape>]) -> i64 {
    v.iter().map(|s| s.area()).fold(0i64, |a, b| a.wrapping_add(b))
}

fn dy_via<T: DyShape + ?Sized>(x: &T) -> i64 {
    x.area()
}

fn dy_tags(v: &[&dyn DyTagged]) -> i64 {
    let mut t = 0i64;
    for x in v {
        t = t.wrapping_add(x.both());
    }
    t
}

fn dy_mk(k: u32, v: i64) -> Box<dyn DyShape> {
    match k % 5 {
        0 => Box::new(DySq { s: v }),
        1 => Box::new(DyRect { w: v, h: v + 1 }),
        2 => Box::new(DyDot),
        3 => Box::new(DyLoud { id: k, v }),
        _ => Box::new(DyWr { v: v as i32 }),
    }
}

fn dy_apply(f: &dyn Fn(i64) -> i64, x: i64) -> i64 {
    f(x)
}

fn dy_run_mut(f: &mut dyn FnMut(i64), xs: &[i64]) {
    for x in xs {
        f(*x);
    }
}

fn dy_adder(k: i64) -> Box<dyn Fn(i64) -> i64> {
    Box::new(move |x: i64| x.wrapping_add(k))
}

struct DyHolder {
    s: Box<dyn DyShape>,
    f: Box<dyn Fn(i64) -> i64>,
}

fn dy_boxed(n: u32, odd: bool) -> Box<dyn Iterator<Item = u32>> {
    if odd {
        Box::new((0..n).filter(|x| x % 2 == 1))
    } else {
        Box::new(0..n)
    }
}

impl PartialEq<u32> for S0 {
    fn eq(&self, other: &u32) -> bool {
        self.f0 == *other
    }
}

fn same<T: PartialEq>(a: &T, b: &T) -> bool {
    a == b
}

fn differ<T: Eq>(a: &T, b: &T) -> bool {
    a != b
}

use std::cmp::Ordering;

impl PartialOrd<u32> for S0 {
    fn partial_cmp(&self, other: &u32) -> Option<Ordering> {
        self.f0.partial_cmp(other)
    }
}

fn largest<T: PartialOrd + Copy>(a: T, b: T) -> T {
    if a > b { a } else { b }
}

fn largest_of<T: PartialOrd + Copy>(xs: &[T]) -> T {
    let mut m = xs[0];
    for i in 1..xs.len() {
        if xs[i] > m {
            m = xs[i];
        }
    }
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

fn top<T: Ord + Copy>(a: T, b: T) -> T {
    a.max(b)
}

#[derive(Debug)]
struct ErrA(u32);
#[derive(Debug)]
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

const C0: [usize; 10] = [39usize; 10];
static G1: Option<u8> = None;
const C2: [i16; 8] = [90i16, -27_579i16, 0xbi16, -15i16, 26131i16, -14i16, 54i16, -32_626i16];
const C3: [bool; 22] = [false; 22];
impl S0 {
    const K4: i64 = 3_601_325_283_243_118_592i64;
}

fn add_i32(a: i32, b: i32) -> i32 {
    if (b > 0 && a > i32::MAX - b) || (b < 0 && a < i32::MIN - b) { a } else { a + b }
}

fn add_u32(a: u32, b: u32) -> u32 {
    if a > u32::MAX - b { a } else { a + b }
}

fn add_u8(a: u8, b: u8) -> u8 {
    if a > u8::MAX - b { a } else { a + b }
}

fn div_i32(a: i32, b: i32) -> i32 {
    if b == 0 || (a == i32::MIN && b == -1) { a } else { a / b }
}

fn div_u8(a: u8, b: u8) -> u8 {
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

fn mul_isize(a: isize, b: isize) -> isize {
    let p = a as i64 * b as i64;
    if p > isize::MAX as i64 || p < isize::MIN as i64 { a } else { a * b }
}

fn sub_i32(a: i32, b: i32) -> i32 {
    if (b < 0 && a > i32::MAX + b) || (b > 0 && a < i32::MIN + b) { a } else { a - b }
}

fn sub_i64(a: i64, b: i64) -> i64 {
    if (b < 0 && a > i64::MAX + b) || (b > 0 && a < i64::MIN + b) { a } else { a - b }
}

fn sub_u16(a: u16, b: u16) -> u16 {
    if a < b { b - a } else { a - b }
}

fn sub_u8(a: u8, b: u8) -> u8 {
    if a < b { b - a } else { a - b }
}

fn f0(a0: [E4; 5], a1: [f32; 3], a2: Pair<i8>, mut a3: usize, a4: E2) -> Result<Result<f32, i32>, E0> {
    match G1 {
        Some(100) => {
            a3 = ({ let b3: usize = a3; (b3 ^ C0[(S0::K4 as usize) % 10]) } & (a3 / 9usize));
        }
        Some(p1) => {
            let mut k4: u32 = 0;
            while k4 < 0 {
                k4 += 1;
                let v5: E1 = E1::V4 { x0: ((S0::K4 & 4611686018427387903) + (S0::K4 & 4_611_686_018_427_387_903i64)), x1: S0::K4, x2: ((k4 | 2_147_483_648) - (k4 & 0b1111111111111111111111111111111)) };
                let v6: bool = C3[(k4 as usize) % 22];
                let mut v7: Option<Option<u8>> = Some((match p1 { 0..10u8 => Some(62u8), 0x16u8 | 254 if (927285.0f64 == 6.64e-129) => G1, p8 if same(&k4, &3329797597u32) => G1, w9 => G1 }));
                {
                    let cl11 = |c10: Result<i64, &'static str>| -> Result<u16, i32> { Ok(1u16) };
                    let cl12 = cl11;
                    println!("f0 copy {:?} {:?}", cl12(Ok(on_ref(&S0::K4, |c13| S0::K4))), cl11(Err(pick::<&'static str>(false, "\u{1F600}!", "quote\"q"))));
                }
            }
            let v14: Result<&'static str, u8> = Ok("caf\u{e9}");
        }
        _ => {
            let mut v15: u32 = (0xa04bfcea & (((u8::make(1283) & 127) + ((211u8).saturating_add(46u8) & 127)) as u32));
        }
    }
    println!("f0 | {:?} | {:?} | {:?}", a0, a4, u64::make(58935));
    if ((add_u32((13i8 as u32), 3_059_631_993u32) % 262144u32) == 0) {
        {
            let h17 = Holder { f: |c16: u16| (79i8 ^ -80i8), n: 54u32 };
            println!("f0 holder {:?} {:?} {}", h17.run(('b18: { if (a4 < a4) { break 'b18 42u16; } 94u16 })), (h17.f)(((0x4du16).checked_sub(21970u16).is_some() as u16)), h17.n);
        }
    }
    {
        let cl20 = move |c19: [f32; 1]| -> S0 { S0 { f0: 64 } };
        let cl21 = cl20;
        println!("f0 copy {:?} {:?}", cl21([(a1[(S0::K4 as usize) % 3]).powi(((2_147_483_647i32) % 5))]), cl20([pick::<f32>(false, 2.0f32, a1[(S0::K4 as usize) % 3]); 1]));
    }
    call0(|| -> Result<Result<f32, i32>, E0> { Ok(call1(|c22: Result<f32, i32>| -> Result<f32, i32> { c22 }, Err(-2_097_558_056i32))) })
}

fn f1() -> Result<isize, i32> {
    match &C2 {
        [p1, p2, _, p3, p4, p5, p6, i16::MIN..-14_298i16] => {
            let v8: u32 = { let b9: u32 = 2097152u32; (b9 ^ 2560446952u32) };
        }
        [i16::MIN..0x1, ..] => {
        }
        [.., -14023, _, p7] => {
            let mut v10: u64 = 42;
            let mut k11: u32 = 0;
            let v12: i32 = loop {
                k11 += 1;
                if k11 > 4 {
                    break ((((-19i8 as i32) & 32_767) * (8i32 & 32767)) | (-15i32 ^ -846035084i32));
                }
                let v13: E1 = E1::V3(v10);
                let v14: Result<i32, i32> = Err(i32::make(3227));
                let v15: usize = first(&C0[..], C0[0]);
            };
        }
        _ => {
            if 'İ'.is_ascii() {
                return Ok(pick::<isize>(C3[(S0::K4 as usize) % 22], 90isize, 129isize));
            }
        }
    }
    let mut v16: f32 = (6.74e-8f32 * f32::NAN);
    match C2 {
        [-1 | 0x1850, p17, p18, 0, p19, -25357..=-3846, p20, _] => {
            let v29: i64 = (pick::<i32>(C3[(p18 as usize) % 22], (1497390821i32).wrapping_add(9i32), -14i32)).into();
            let v30: i32 = (((1608102469i32) >> 1).abs()).rem_euclid((((15i32 & 1073741823i32) - (((-19427746i32 ^ 459449174i32)).rem_euclid((-2137979908i32 & 1073741823) + 1) & 0x3fffffff)) & 1073741823) + 1);
        }
        [..] => {
        }
        [p21, p22, -4096..=96, p23, p24, p25, _, p26] => {
        }
        [p27, _, _, _, p28, .., -22_524..-22481i16] => {
            let mut v16: i64 = (((S0::K4 / -5i64) & 2147483647) * (twice(|c32| -> i64 { call1(|c33: i64| 1i64, S0::K4) }, 97i64) & 2147483647));
        }
        _ => {
            let v34: [u64; 1] = [94u64];
            let mut v35: usize = call2(|c36: E1, c37: E5| -> usize { C0[(S0::K4 as usize) % 10] }, E1::V1 { x0: call1(|c38: char| -> i32 { -4i32 }, '~'), x1: (46u32).saturating_add(21u32) }, pick((C2.cmp(&pick::<[i16; 8]>(C3[(S0::K4 as usize) % 22], [(match (C2[(S0::K4 as usize) % 8]).cmp(&C2[(S0::K4 as usize) % 8]) { Ordering::Less => 1i16, Ordering::Equal => C2[1], Ordering::Greater => -7i16 }), pick(C3[(S0::K4 as usize) % 22], C2[(S0::K4 as usize) % 8], 11_830i16), top(C2[(S0::K4 as usize) % 8], C2[7]), C2[(S0::K4 as usize) % 8], mul_i16(18i16, C2[(S0::K4 as usize) % 8]), (if C3[21] { C2[(S0::K4 as usize) % 8] } else { C2[(S0::K4 as usize) % 8] }), 96i16, C2[(S0::K4 as usize) % 8]], [C2[3], C2[1], C2[(S0::K4 as usize) % 8], 22_960i16, call1(|c39: usize| C2[c39 % 8], C0[(S0::K4 as usize) % 10]), first(&C2[..], C2[1]), 82i16, i16::make(99945)])) == Ordering::Less), E5::V0 { x0: u16::make(33743) }, E5::V0 { x0: 46u16 }));
        }
    }
    for i40 in 0..C0.len() {
        {
            let cl44 = |c41: i64| -> (u64,) {
                let cl43 = |c42: Option<u16>| (((3u64 | 9_223_372_036_854_775_808) - (511u64 & 9223372036854775807)),);
                cl43(None)
            };
            println!("f1 nest {:?}", cl44(0x1fi64));
        }
        let None = G1 else { return call2(|c45: Result<isize, i32>, c46: E1| -> Result<isize, i32> { (if (c46 >= E1::V4 { x0: (50 >> (7790166310399396167u64 & 63)), x1: (S0::K4 & S0::K4), x2: u32::from(24_471u16) }) { c45 } else { Ok(15isize) }) }, Ok(pick(C3[(S0::K4 as usize) % 22], 715932150isize, 895943706isize)), E1::V1 { x0: -1150633828i32, x1: ((84 & 32767) * (49 & 32_767u32)) }); };
        let Some(78u8) = G1 else { continue; };
    }
    let v47: i16 = C2[3];
    (if (add_u8(138u8, u8::make(91134)) != ((5625350108037415 * (build::<u64>(284) & 255)) as u8)) { Ok((682_057_383isize).rem_euclid((64isize & 1073741823) + 1)) } else { (if (('\u{e9}').is_whitespace() || (24u64 > 1u64)) { pick((C3 == [{ let r48: bool = by_ref(&|| false); r48 }; 22]), Ok(mul_isize(isize::MIN, -1711928077isize)), Err((0x8a3babi32 ^ -1i32))) } else { Err(-1019132268i32) }) })
}

fn f5(a0: Pair<Pair<u16>>) -> ([i32; 5],) {
    let v1 = S0 { f0: twice(|c2: u32| 4294967295u32, 1_391_068_867u32) };
    let mut o3: Option<u32> = Some(0);
    while let Some(n4) = o3 {
        o3 = if n4 == 0 { None } else { Some(n4 - 1) };
        let mut v5: u8 = 127;
        if let Some(175) = G1 {
            if let None = G1 {
                {
                    let mut w7: [u32; 6] = [32u32, 59u32, 0x7u32, 15u32, 0x200001u32, 6u32];
                    for x6 in &mut w7 {
                        *x6 = u32::make(*x6);
                        {
                            let dv10: i64 = (on_ref(&G1, |c9: &Option<u8>| (S0::K4).rem_euclid((-6922946928620164690i64 & 4611686018427387903) + 1))) & 0xfff;
                            let dt8 = DySq { s: dv10 };
                            let dv12: i64 = ((i64::MIN % i64::MIN)) & 0xfff;
                            let dt11 = DySq { s: dv12 };
                            let dv14: i64 = (((pick::<i64>(C3[(n4 as usize) % 22], S0::K4, -8_818_410_186_078_923_154i64) & 4611686018427387903) - ((S0::K4 / ((S0::K4 & 4611686018427387903) + 1)) & 4611686018427387903i64))) & 0xfff;
                            let dt13 = DySq { s: dv14 };
                            println!("f5 dt {}", dy_tags(&[&dt11, &dt8, &dt13]));
                        }
                        let v15: Option<i8> = (if matches!(v5, 135u8) { (if ('\u{1F600}'.is_alphabetic() && (C3[(S0::K4 as usize) % 22] | C3[(v5 as usize) % 22])) { None } else { Some((124i8 % ((-14i8 & 63) + 1))) }) } else { Some(32i8) });
                        if C3[9] {
                            println!("f5, {:#?}, {:9}, {:?}, {:e}", v1, (((pick::<u16>(C3[4], a0.a.b, a0.a.b) & 32767) + (a0.a.a & 32767)) & a0.a.a), C2, S0::K4);
                        } else {
                            if let Some(4) = v15 {
                                let mut v16: [i8; 590] = pick::<[i8; 590]>(((v5 | div_u8(0x59u8, v5)) <= <u8 as Make>::make(*x6)), [<i8 as Make>::make(*x6); 590], call2(|c17: u32, c18: Result<u32, u64>| [11i8; 590], <u32 as Make>::make(*x6), Err(0x5du64)));
                                {
                                    let h20 = Holder { f: |c19: E0| S0 { f0: u32::make(76351) }, n: 44u32 };
                                    let r22: S0 = h20.run(twice(|c21| E0::V0 { x0: 61 }, E0::V0 { x0: 84166035 }));
                                    println!("f5 holder {:?} {:?} {}", r22, (h20.f)((if ('9').is_ascii_graphic() { E0::V0 { x0: 45 } } else { E0::V0 { x0: pick::<i32>(C3[(S0::K4 as usize) % 22], -569_370_963i32, 33i32) } })), h20.n);
                                }
                            }
                            {
                                let dv23: i64 = (S0::K4) & 0xfff;
                                let df24: Box<dyn Fn(i64) -> i64> = Box::new(move |x: i64| x.wrapping_mul(dv23).wrapping_add(3));
                                let dv25: i64 = ((S0::K4 % -17592186044416i64)) & 0xfff;
                                let dv26: i64 = (-8979726142486983233i64) & 0xfff;
                                let dv28: i64 = ((((match S0::K4 { 40 => S0::K4, 20 | 1_883_056_074_401_101_876 => S0::K4, _ => S0::K4 }) & 4611686018427387903) + (S0::K4 & 4611686018427387903))) & 0xfff;
                                let dv29: i64 = ((((-22223) | -16882i16) as i64)) & 0xfff;
                                println!("f5 df {} {} {}", dy_apply(&*df24, dv25), dy_apply(&|x| x - dv23, dv26), dy_adder(dv28)(dv29));
                            }
                        }
                    }
                    println!("f5 fv {:?}", w7);
                }
                let v30: f32 = by_ref(&|| -> f32 { (-25.421f32 * 98.650f32) });
            }
            match &C2[..] {
                [_, _, ..] => {
                }
                [p31, -32_768..-12908, .., _, p32] => {
                    let Some(p34) = G1 else { return (pick(C3[(S0::K4 as usize) % 22], [-714448318i32, -11i32, 43i32, call2(|c35, c36| 27i32, E3::V0 { x0: (C3[(v5 as usize) % 22] || C3[14]), x1: a0.b.b }, Pair { a: 15305981807419515638u64, b: (conv_err(-14i32) as u64) }), (1534897319i32 ^ 462318747i32)], [-2i32, 32i32, 14i32, 65535i32, call2(|c37, c38| c38, "quote\"q", 98i32)]),); };
                }
                [..] => {
                    {
                        let mut w39: Vec<i8> = vec![118i8, -32i8, on_ref(&G1, |c40: &Option<u8>| 4i8), (match ((1i32 % ((-5i32 & 1073741823) + 1)) % 16384i32) { 0 => -117i8, _ => 17i8 }), ((i8::make(60391)).count_ones() as i8), 0x15i8];
                        println!("f5 it {:?}", w39.into_iter().rev().map(|x41| 142u8).max_by_key(|x43| (2048i32).saturating_mul(92i32)));
                    }
                }
                [-11, p33] => {
                }
                _ => {
                }
            }
        }
    }
    let mut k44: u32 = 0;
    while k44 < 0 {
        k44 += 1;
        let v45: u8 = 140;
        {
            let w46 = Tw { a: Tk { id: 7 }, b: Tk { id: 8 }, n: 32u32 };
            let cl47 = || (w46.a.id, w46.n);
            println!("f5 tw {:?} {}", cl47(), w46.b.id);
            drop(cl47);
            println!("f5 tw end {}", w46.b.id);
        }
    }
    let v48: isize = 16;
    match (<u16 as Make>::make(66317) as u8) {
        47 | 65 | 255u8 => {}
        0x10 => {
            print!("f5 {:?}\n", C0);
        }
        w49 => {}
    }
    {
        let cl52 = |c50: (i32, usize)| move |c51: E1| E5::V0 { x0: (78u16).checked_add(54u16).unwrap_or(64_663u16) };
        let cl53 = cl52((74i32, C0[2]));
        println!("f5 mk {:?}", cl53(E1::V3(twice(|c54| c54, 992_217_748_766_087_534u64))));
        let cl58 = keep(cl53);
        println!("f5 mk {:?} {:?}", cl58(E1::V0), cl52((73i32, (Holder { f: |c55: [isize; 1]| 67usize, n: 79u32 }).run([v48])))(call1(|c56: E1| c56, E1::V3({ let b57: u64 = 144115188075855872u64; (b57 ^ 2_729_631_686_891_216_488u64) }))));
    }
    let mut k59: u32 = 0;
    while k59 < 1 {
        k59 += 1;
        let mut v60: i8 = (((97 % ((40i8 & 0x3f) + 1)) & 7) * (52 & 7));
        let mut v61: u64 = 10301824296676061939;
        println!("f5, {}, {:>3$}, {}", k44, k59, v48, 1);
    }
    let mut v1: (Option<u32>,) = (None,);
    {
        let h65 = Holder { f: move |c63: [usize; 2]| ('b64: { if (C2 <= C2) { break 'b64 pick(C3[(S0::K4 as usize) % 22], -1_997_052_212i32, 1_934_560_050i32); } add_i32(-1169121194i32, 1i32) }), n: 13u32 };
        println!("f5 holder {:?} {:?} {}", h65.run([(C0[1] & C0[(S0::K4 as usize) % 10]), (52usize >> (0b1111111111usize & 31))]), (h65.f)([1024usize; 2]), h65.n);
    }
    let mut k66: u32 = 0;
    while k66 < 4 {
        k66 += 1;
        if (C0[(k59 as usize) % 10] != C0[(k59 as usize) % 10]) {
            {
                let cl70 = |c67: E4| -> Pair<E3> {
                    let cl69 = move |c68: E0| -> Pair<E3> { Pair { a: E3::V1(pick(C3[(k44 as usize) % 22], 1u8, 77u8)), b: E3::V0 { x0: (C3[8] ^ C3[19]), x1: pick::<u16>(C3[(S0::K4 as usize) % 22], a0.b.b, a0.a.b) } } };
                    cl69(E0::V0 { x0: -1_922_015_428 })
                };
                println!("f5 nest {:?}", cl70(E4::V0((if C3[(k59 as usize) % 22] { k44 } else { k59 }))));
            }
            match k66 {
                614_550_415..=1578193505 => {
                    {
                        call_mut(|c72| println!("f5 pm {:?}", (Holder { f: |c73: S0| c73, n: 93u32 }).run((match k59 { 0 | 32767u32 => S0 { f0: k66 }, 88 | 0x2ed5b46f => S0 { f0: (k44 & k66) }, p74 => S0 { f0: <u32 as Make>::make(44363) } }))), -40.327f32, 2);
                    }
                    let mut v75: Option<u16> = call1(|c76: Option<u16>| -> Option<u16> { c76 }, Some(call_once(move || a0.a.b)));
                }
                1430320199..1_430_320_245 => {
                    let mut v1: Option<i32> = Some(100i32);
                    if (i32::default() == (1_415_740_268i32).rem_euclid((pick::<i32>(true, 0b1000000i32, 68i32) & 1073741823) + 1)) {
                        break;
                    }
                }
                _ => {
                    if (a0 == pick((50u8 != { let b78: u8 = 94u8; (b78 ^ 117u8) }), (if (!C3[3]) { a0 } else { Pair { a: Pair { a: ((a0.b.a & 127) * (a0.a.a & 127)), b: a0.a.a }, b: a0.b } }), a0)) {
                        let v79: i16 = (18u8).into();
                        let mut v80: bool = C3[(v79 as usize) % 22];
                    } else if ({ let b81: u64 = 18446744073709551614u64; (b81 ^ (8_796_093_022_207u64).wrapping_sub(50u64)) } < ((13969486386984638862u64).count_ones() as u64)) {
                        {
                            let mut w82: Vec<u32> = vec![1u32, k66, 18u32];
                            w82.sort();
                            w82.reverse();
                            let mut x85 = 0u32;
                            w82.sort_by(|x83, x84| { x85 += 1; x84.cmp(x83) });
                            println!("f5 cmp {}", x85);
                            println!("f5 so {:?}", w82);
                        }
                    } else {
                        let mut v86: Option<Pair<usize>> = Some(Pair { a: 18usize, b: C0[(S0::K4 as usize) % 10] });
                    }
                }
            }
            for i87 in -20i64..-18i64 {
                let v88: usize = ((((a0.a.a & 127) * ((a0.b.a % (a0.a.b | 1)) & 127))).saturating_add(31_810u16)).into();
                println!("f5, {:>1$}, {i87:+3}", i87, 2);
                let r90: u64 = (('b89: { if ('\r' != '\u{e9}') { break 'b89 0xd770e10f65c88aecu64; } 0x20000000000u64 }) % 2u64);
                println!("f5 rem {} {}", r90, r90 != 0);
                for i91 in 2i32..0b10i32 {
                    match S0::K4 {
                        -7901764443675343964i64..=604_189_592_715_025_927 => {}
                        w92 => {
                            let mut v93: i32 = mul_i32(i91, ((255i32 & 1_073_741_823i32) - (i91 & 1073741823)));
                        }
                    }
                    let mut v94: u64 = ('b95: { if (!C3[(S0::K4 as usize) % 22]) { break 'b95 r90; } 37u64 });
                    {
                        println!("f5 it {:?}", C0.iter().filter(|&&x96| first(&C3[..], pick(C3[x96 % 22], false, C3[x96 % 22]))).step_by(1).fold(84usize, |x98, x99| x98));
                    }
                }
            }
        }
    }
    let v100: i64 = 7357721285440023039;
    {
        let os101: Option<String> = None;
        println!("f5 ad {:?} {}", os101.as_deref(), os101.as_deref().unwrap_or("none").len());
    }
    let mut k102: u32 = 0;
    let v103: i64 = loop {
        k102 += 1;
        if k102 > 4 {
            break ((call0(|| sub_i64(v100, 28i64)) & 4611686018427387903) - (40i64 & 4611686018427387903));
        }
        let v104: u32 = ((k102 ^ k59)).wrapping_sub(compose(|c105: u32| on_ref(&(twice(|c108| -> E0 { c108 }, E0::V0 { x0: pick(C3[(k66 as usize) % 22], 64i32, -7i32) })), |c107: &E0| (match S0::K4 { -1 if (-8191i32 < -10) => *c107, -513i64..=6_965_606_035_638_615_816 => *c107, _ => E0::V0 { x0: 77 } })), |c106| u32::make(74266), ((u32::make(66535)).abs_diff(k102) as u32)));
        if (-483289.9f32 >= pick::<f32>(k44.cmp(&k59).is_ge(), f32::NAN, (0.1f32 + 74.437f32))) {
            break S0::K4;
        }
    };
    let mut v109: i8 = (-(-93 >> 1));
    (match v103 { -8_908_275_875_670_087_187i64 | -4527014133353035593 | 4_999_232_536_566_145_221 | 7_122_698_001_794_402_248 => ([twice(|c111: i32| c111, 86i32), (93i32 << (34u64 & 31)), <i32 as Make>::make(8805), 2_097_151i32, -29324470i32],), 5476734694790577237i64 => pick::<([i32; 5],)>((C0.cmp(&[(C0[(k44 as usize) % 10] << (11_316u16 & 31)); 10]) == Ordering::Less), (match v109 { p112 @ 20i8..=50 => (pick(C3[(v48 as usize) % 22], [((-480442726i32 & 1_073_741_823) + (20i32 & 1073741823)), pick(C3[(k59 as usize) % 22], -512i32, 72i32), i32::make(18816), 81i32, 97i32], [((1686214515i32 & 0x3fffffff) - (0b1000010i32 & 0b111111111111111111111111111111)), <i32 as Make>::make(57882), 50i32, 470752996i32, (81.176f32 as i32)]),), -82..=49 if ((C0[(v48 as usize) % 10] > C0[(k59 as usize) % 10]) | (474314.6532f32 <= -590671.096f32)) => ([1i32; 5],), 73..=91 => (pick(false, [((-1340845856i32 & 32767) * (-14i32 & 32767)), (0i32 % ((i32::MIN & 1073741823) + 1)), 1_905_613_552i32, 20i32, (-8i32 | 51i32)], [0x3d95a58bi32; 5]),), p113 @ -16..=89 => ([69i32; 5],), w114 => (once1(|c115: Result<isize, i32>| -> [i32; 5] { [((-1959626267i32) & 255).pow((0xffu32) & 3), 0x33211442i32, ((13i32 & 1073741823) - (26i32 & 1073741823)), pick::<i32>(C3[(S0::K4 as usize) % 22], 44i32, -972_430_996i32), (!0b101011i32)] }, Err(pick(C3[4], 189_402_551i32, 262145i32))),) }), (match k59 { 0x8e6f1f84 => ([twice(|c117: i32| c117, -16i32), sub_i32(46i32, -925230987i32), (v48 as i32), <i32 as Make>::make(95218), i32::MIN],), w116 => ([0b1001001i32; 5],) })), -6146325037950680182 | -12 => by_ref(&|| -> ([i32; 5],) { ([(match (k66 % 127u32) { 0 => 819905803i32, _ => 92i32 }), 12i32, ((-183_493_517i32 & 0x3fffffff) + (80i32 & 1073741823)), (-12i32 / ((0i32 & 1073741823i32) + 1)), pick(true, 6i32, -4194304i32)],) }), -1736050749821757306 => ([i32::from(v109); 5],), w110 => ([(71i32 | -324497199i32), 64i32, (0b1001001i32 % ((86i32 & 1073741823i32) + 1)), 517_589_685i32, div_i32(87i32, 536_558_472i32)],) })
}

fn f7(a0: u64, mut a1: Option<E2>, mut a2: E2, a3: &mut E0, a4: (f64, S0, E0), a5: S0) -> Pair<Option<bool>> {
    {
        let cl6 = |c1: E4| move |c2: i64| -> Option<bool> { twice(|c3: Option<bool>| -> Option<bool> { compose(|c4: Option<usize>| S0 { f0: call0(move || 2006436387u32) }, |c5| -> Option<bool> { None }, Some(usize::make(66038))) }, pick(C3[(S0::K4 as usize) % 22], Some((C3[(c2 as usize) % 22] ^ C3[(S0::K4 as usize) % 22])), Some(C3[13]))) };
        let cl7 = cl6(E4::V0((a5.f0 & a5.f0)));
        println!("f7 mk {:?}", cl7(S0::K4));
        println!("f7 mk {:?} {:?}", cl7(S0::K4), cl6(E4::V0((a5.f0 / 2_147_483_648u32)))(S0::K4));
    }
    {
        let mut da8: Vec<i64> = Vec::new();
        dy_run_mut(&mut |x| da8.push(x * 2), &[]);
        println!("f7 dr {:?}", da8);
    }
    let v9: [char; 293] = ['\u{1F600}'; 293];
    match G1 {
        Some(254) if (C2.cmp(&C2) == Ordering::Greater) => {
            if (C3[(S0::K4 as usize) % 22] == C3[(a0 as usize) % 22]) {
                match a2 {
                    E2::V1(p11) => {
                        let (mut v23, v24): ([i16; 1], u32) = (match a1 { Some(p16) if (-2.455f32 < (match a4 { (p17, _, E0::V0 { x0: _ }) => 983713.0f32, (p18, S0 { f0: _ }, p19) if (((70u16 | 0b1000000000000000) - (21_493u16 & 32767)) > 0x11) => -96.917f32, (p20, ..) => -866916.67278f32, _ => 989218.94101f32 })) => ([(C2[(a0 as usize) % 8] >> (1u8 & 15))], ((656900 | 0x68a40c92i32) as u32)), _ => ([i16::from(45u8)], a4.1.f0) });
                    }
                    E2::V2(..) => {}
                    w14 => {}
                }
                {
                    let mut a25: usize = usize::make(a5.f0);
                    let mut cl27 = |c26: usize| { a25 = (((C0[(a0 as usize) % 10] % (a25 | 1))) & 255).pow((a4.1.f0) & 3); };
                    cl27((C0[(S0::K4 as usize) % 10] & pick(C3[4], C0[(S0::K4 as usize) % 10], C0[2])));
                    cl27(((match S0::K4 { -858629187030466000..-858_629_187_030_465_977 if (!(match a2 { E2::V1(_) => true, _ => false })) => 0x9ba1ae1usize, i64::MIN..79 => 29usize, 27 => 0x0usize, _ if (a5.cmp(&S0 { f0: a4.1.f0 }) == Ordering::Less) => 59usize, 0x5 | 50i64 | 8740110428066731140 => C0[7], _ => C0[3] }) % (((0x47f1f5abusize | 2_147_483_648) - (C0[6] & 2147483647)) | 1)));
                    cl27(C0[6]);
                    println!("f7 acc {:?}", a25);
                }
                {
                    let cl33 = |c30: E3| move |c31: u8| pick((match S0::K4 { i64::MIN..10i64 => true, _ => false }), E1::V0, E1::V3(twice(|c32| a0, a0)));
                    let cl34 = cl33(E3::V0 { x0: '\u{10FFFF}'.is_ascii_digit(), x1: ((0xd9c7 & 127) * (15776u16 & 127)) });
                    println!("f7 mk {:?}", cl34((0b1000111u8 % 128u8)));
                    println!("f7 mk {:?} {:?}", cl34(u8::make(a4.1.f0)), cl33(E3::V3((236726452 % ((914_348_359 & 1073741823) + 1))))(0x32u8));
                }
            } else if (both(&S0::K4, &a0) < <S0 as Val>::twice(&a5)) {
                {
                    let h36 = Holder { f: move |c35: E2| -> Pair<[u16; 1]> { Pair::new([256u16], [33_595u16; 1]) }, n: 89u32 };
                    println!("f7 holder {:?} {:?} {}", h36.run((|c37: E2| -> E2 { pick(C3[11], c37, c37) })(E2::V1(-1344801859))), (h36.f)(pick(less(&a2, &a2), E2::V0, E2::V3 { x0: a0, x1: call2(|c38: S0, c39: u32| S0::K4, a5, a4.1.f0), x2: ((S0::K4 & 4611686018427387903) + (S0::K4 & 4611686018427387903)) })), h36.n);
                }
            }
        }
        w10 => {
            let S0 { f0: _ }: S0 = a4.1;
            let mut v41: Option<E1> = Some(E1::V4 { x0: S0::K4, x1: ((S0::K4 & 4611686018427387903i64) - (S0::K4 & 4611686018427387903)), x2: (a4.1.f0 ^ a4.1.f0) });
        }
    }
    let v9: Option<char> = (if ((keep(|c43: (char, usize)| on_ref(&(-1_038_912_375i32), |c44: &i32| 60i32))((v9[32], first(&C0[..], C0[6]))) % 1000i32) < 0) { Some(v9[(a0 as usize) % 293]) } else { (if (0x2fisize > ((1_775_404_487 & 32767) * (isize::MIN & 32767))) { ('b45: { if (C3[(a0 as usize) % 22] & C3[(S0::K4 as usize) % 22]) { break 'b45 None; } Some('\u{4e2d}'.to_ascii_lowercase()) }) } else { keep(|c46: Option<char>| -> Option<char> { Some(' ') })(None) }) });
    let v48: S0 = S0 { f0: <u32 as Make>::make(a5.f0) };
    if (a1 == None) {
        {
            let mut w50: Vec<usize> = Vec::from([1335321238usize, C0[(a0 as usize) % 10]]);
            for x49 in w50 {
                {
                    let os51: Option<String> = Some(String::from("a b"));
                    println!("f7 ad {:?} {}", os51.as_deref(), os51.as_deref().unwrap_or("none").len());
                }
                println!("f7{:#02x}", <i8 as Make>::make(a5.f0));
                if ((a4.0).is_nan() != (('٣'.to_ascii_uppercase()).to_digit(36) == Some(4))) {
                    return Pair::new(Some(C3[18]), None);
                }
            }
        }
    } else if (v48 == S0 { f0: v48.f0 }) {
        let v52 = (-634_525_376i32 & ((-1i32 & 1073741823) + (div_i32(twice(|c53| c53, -591242350i32), -813178236i32) & 1073741823)));
        for i54 in -8i32..-7 {
            print!("f7 | {:b}\n", a0);
            if ((compose(|c55| -> (i16, i32) { (call1(|c57| C2[(S0::K4 as usize) % 8], C3[(S0::K4 as usize) % 22]), (246827.36f64 as i32)) }, |c56: (i16, i32)| 0x3fusize, v48) > <usize as Make>::make(a4.1.f0)) | ((C0 >= C0) == (a1 == a1))) {
                return Pair { a: Some(false), b: Some(false) };
            }
            let v58: u16 = (u16::from((68i16 < C2[(v52 as usize) % 8])) % ((((v52 & 1073741823) - (v52 & 1073741823)) as u16) | 1));
            {
                let mut a59: bool = C3[4];
                let mut cl62 = |c60: bool| { a59 = ('b61: { if matches!(S0::K4, -498452638545276284..=3_788_244_126_091_949_618) { break 'b61 C3[(a0 as usize) % 22]; } C3[6] }); };
                call_mut(cl62, true, 2);
                println!("f7 acc {:?}", a59);
            }
        }
    } else {
        {
            let mut w63: Vec<i64> = vec![65i64, -31i64, 12i64, (<i64 as Make>::make(a4.1.f0) % ((4_042_216_483_046_466_989i64 & 4611686018427387903) + 1)), 53i64, S0::K4, 48i64, (match ((6370806788684326202i64 ^ 88i64)).cmp(&S0::K4) { Ordering::Less => S0::K4.val(), Ordering::Equal => 70368744177665i64, Ordering::Greater => -3i64 })];
            w63.retain(|&x66| C3[(x66 as usize) % 22]);
            w63.sort();
            w63.sort_unstable();
            println!("f7 so {:?}", w63);
        }
    }
    let v67: [usize; 421] = pick(((77i8 % -4i8) < 0), (if (0b1010111u16 <= 4922) { [65usize; 421] } else { [((2058063655usize | 2147483648) - (C0[(S0::K4 as usize) % 10] & 2147483647)); 421] }), (|c68: u16| -> [usize; 421] { pick((!C3[18]), [C0[(c68 as usize) % 10]; 421], [C0[(S0::K4 as usize) % 10]; 421]) })((20u16).rem_euclid(((86u16 & 32767) + (1817u16 & 32767)) | 1)));
    let mut c69: u32 = 0;
    let mut s71 = &C0[..];
    let mut i70: usize = 0;
    while i70 < s71.len() {
        s71 = &s71[1..];
        c69 ^= (s71[i70] == s71[i70]) as u32;
        i70 += 1;
    }
    println!("f7 rf {}", c69);
    Pair { a: (if C3[6] { Some(C3[(a0 as usize) % 22]) } else { Some((C2[5] <= C2[(a0 as usize) % 8])) }), b: Some('é'.is_ascii_whitespace()) }
}

impl S0 {
    fn f2(self, a0: &mut [i32; 2]) -> (E0,) {
        let t1: Option<u16> = Some(0xcu16);
        print!("f2, {:?}, {:?}\n", t1, C3[(S0::K4 as usize) % 22]);
        if (((-1.0f32 % 27.401f32) != -39.895f32) | (27u16 < 40118)) {
            let mut v2: i64 = ((match S0::K4 { -6..=0 => both(&self, &self), -3650080944074704387 => S0::K4, 15i64 if (pick::<f64>(true, 76.222f64, -26.232f64)).is_nan() => (-(S0::K4 >> 1)), 81 => build::<isize>((self.f0 % 1000)), 87 => S0::K4, _ => (C3[(S0::K4 as usize) % 22] as i64) }) & by_ref(&|| S0::K4));
            {
                let cl6 = |c4: i8| move |c5: i32| self.f0;
                let cl7 = cl6(i8::MIN);
                println!("f2 mk {:?}", cl7(-67108863i32));
                let cl9 = keep(cl7);
                println!("f2 mk {:?} {:?}", cl9(a0[(v2 as usize) % 2]), cl6(call1(|c8| 0x48i8, (self.f0 + self.f0)))((!call0(|| a0[(v2 as usize) % 2]))));
            }
        } else {
            {
                let t10 = Tk { id: 1 };
                let t11 = Tk { id: 2 };
                let cl13 = move || t11.id * 2 + t10.id + (('b12: { if ('A').is_ascii_punctuation() { break 'b12 self.f0; } ((524288u32 | 2147483648) - (0xfc7eb0cu32 & 2147483647)) })) % 7;
                if (self.f0 == self.f0) {
                    println!("f2 tk {}", call_once(cl13));
                }
                println!("f2 tk end");
            }
            let mut v14: u8 = 15;
        }
        let mut k15: u32 = 0;
        let v16: char = loop {
            k15 += 1;
            if k15 > 3 {
                break ((((222u8 & 7) * (255u8 & 7)) as char)).to_ascii_lowercase();
            }
            let v17: u16 = ((G1.cmp(&G1).reverse().is_gt() && C3[(k15 as usize) % 22])).into();
            println!("f2, {}, {:?}", k15, G1);
            let mut v18: i32 = 29;
            let mut v19: S0 = pick(('z').is_ascii_whitespace(), self, self);
        };
        match S0::K4 {
            0..=94 => {
                {
                    let mut da22: Vec<i64> = Vec::new();
                    dy_run_mut(&mut |x| da22.push(x * 2), &[38, -22]);
                    println!("f2 dr {:?}", da22);
                }
            }
            p20 @ -8664680326704099896i64..=4623673937357236805 => {
                let mut v23: usize = ((('b24: { if ('A').is_ascii_lowercase() { break 'b24 C0[(p20 as usize) % 10]; } ((76usize & 32767) * (usize::make(self.f0) & 32767)) }) | 2_147_483_648) - (usize::from('é'.is_ascii_whitespace()) & 2147483647));
                let None = G1 else { return (E0::V0 { x0: (match k15 { 13 => a0[(S0::K4 as usize) % 2], w25 => -1_585_554_165i32 }) },); };
            }
            3_322_401_615_218_908_850 => {
                {
                    let mut it27 = (5i32..=5i32).map(|x26| { println!("f2 fx {:?}", x26); x26 }).peekable();
                    println!("f2 pk {:?}", it27.peek());
                    println!("f2 pk {:?} {:?}", it27.next(), it27.peek());
                    println!("f2 pk {}", it27.count());
                }
            }
            w21 => {}
        }
        if (on_ref(&C3[12], |c28| first(&C3[..], false)) != call1(|c29| -> bool { first(&C3[..], C3[14]) }, call2(|c30, c31| -> E0 { E0::V0 { x0: (*a0)[(c30 as usize) % 2] } }, 1603626612i32, (<S0 as Val>::twice(&self), (conv_err(a0[(k15 as usize) % 2]) as i32))))) {
            unreachable!();
        }
        let v32: u64 = ((13265165384220736857 & 9223372036854775807) + (((pick::<u64>(((177u8 % 16u8) != 0), call_once(|| 15359500023856695853u64), ((0b0u64).leading_zeros() as u64))).abs_diff(pick::<u64>(matches!(G1, None), 6u64, 29u64)) as u64) & 9223372036854775807));
        let r33: i32 = ((*a0)[(v32 as usize) % 2] % -3i32);
        println!("f2 rem {} {}", r33, r33 != 0);
        let mut v34: u16 = sub_u16(9009u16, ((<u16 as From<bool>>::from(false) & 127) * (16385u16 & 127)));
        match &C2 {
            [p35, p36, 6717, p37, p38, p39, p40, _] => {
                let v47: u64 = (u32::from(44_168u16)).into();
            }
            [p41, p42, _, p43, p44, p45, p46, -29..-9] => {
            }
            _ => {
            }
        }
        if (match r33 { 29..41i32 => true, _ => false }) {
            {
                let w48 = Tw { a: Tk { id: 3 }, b: Tk { id: 4 }, n: ((self.f0 & 32767) * (k15 & 32_767)) };
                let cl49 = || (w48.a.id, w48.n);
                println!("f2 tw {:?} {}", cl49(), w48.b.id);
                println!("f2 tw end {}", w48.b.id);
            }
            if ' '.is_ascii_whitespace() {
                let v50: i64 = (58u8).into();
            }
        }
        match S0::K4 {
            p51 @ -6484339644473999287..=-8191i64 => {}
            0..=50 => {}
            29 => {
                let v32: Result<(u32,), E1> = (if (match v34 { 249..255 => true, _ => false }) { Ok((45u32,)) } else { Ok((3_454_678_012u32,)) });
            }
            w52 => {}
        }
        (E0::V0 { x0: (match (self.f0 % 31u32) { 0 => a0[(S0::K4 as usize) % 2], _ => a0[(v34 as usize) % 2] }) },)
    }

    fn f3(&self, a0: &[char], a1: u8, a2: (Result<u32, &'static str>, Option<i32>, Result<bool, i32>)) -> E4 {
        let v1 = (if 'İ'.is_ascii_lowercase() { E2::V0 } else { E2::V0 });
        print!("f3 {C2:?} {:#?} {:?} {:13}\n", C0, C0, S0::K4);
        match a0 {
            ['\0'..=' ', ..] => {
            }
            [p2, p3, 'Q' | '\''] => {
            }
            [_, .., p4, _, p5] => {
                let v1: E1 = pick::<E1>((62i8 >= -33i8), E1::V1 { x0: -160222712i32, x1: u32::make(self.f0) }, E1::V1 { x0: pick::<i32>(C3[(a1 as usize) % 22], 76i32, 0xdf19b56i32), x1: (((*self).f0 & 32767) * (390449105 & 32_767)) });
                {
                    let mut w10: Vec<i32> = vec![-12i32];
                    for x8 in (9u64..16u64).filter(|&x9| call0(|| C3[(S0::K4 as usize) % 22])).rev().zip(w10.iter()).map(|(x11, x12): (u64, &i32)| ((x11 & 9223372036854775807) + (x11 & 9223372036854775807))) {
                        {
                            let t13 = Tk { id: 5 };
                            let t14 = Tk { id: 6 };
                            let cl15 = move || { println!("in {}", t14.id); t13.id };
                            println!("f3 tk {}", cl15());
                            println!("f3 tk end");
                        }
                        let v16: u32 = 30u32;
                    }
                }
            }
            [r6 @ ..] => {
                let mut v17: (E5,) = (E5::V0 { x0: ((20_395 & 127) * (39772 & 127)) },);
                let v18 = ((((-131071i32 >> 1) % -1i32) & 32767) * (-809193692i32 & 32767));
            }
            _ => {
                let v19: bool = pick('\u{10FFFF}'.is_uppercase(), false, (-54.272f64 == 66.504));
            }
        }
        let mut v20: u32 = ((u32::default() & 32_767) * (self.f0 & 32767));
        match C2 {
            [-11..=53i16, p21, _, _, p22, p23, .., _, p24] => {
                let v28: (Option<i16>,) = once1(move |c29: Result<char, i32>| -> (Option<i16>,) { ('b30: { if ('\u{1F600}'.is_ascii_graphic() && (C3[(a1 as usize) % 22] || C3[(p22 as usize) % 22])) { break 'b30 call1(|c31| -> (Option<i16>,) { (None,) }, S0 { f0: v20 }); } (pick(C3[(p22 as usize) % 22], Some(p22), Some(20_812i16)),) }) }, Ok(pick(C3[5], a0[(v20 as usize) % a0.len()], a0[(v20 as usize) % a0.len()])));
            }
            [p25, -21_006..-20_961, _, -790..=19244, -9983..=-8, p26, _, p27] => {
            }
            _ => {
                if matches!(v20, 18u32 | 76u32 | 3099799596 | 4051691053 if (1u8 <= a1)) {
                    return E4::V0(self.f0);
                }
                let v32: (E4, E5, u16) = (compose(|c33: S0| -> Option<u16> { Some(63678u16) }, |c34: Option<u16>| E4::V0(u32::make(self.f0)), *self), pick(C3[(v20 as usize) % 22], E5::V0 { x0: (50 >> (-103i8 & 15)) }, E5::V0 { x0: 1u16 }), ((18u16 & 127) * (44208u16 & 127)));
            }
        }
        println!("f3{:+}{:#x}{:#?}{:?}", ((sub_i32(pick(C3[13], -3i32, 0i32), -623_495_483i32) & 1073741823) - (((788274953i32).rem_euclid((12i32 & 1_073_741_823) + 1) << (a1 & 31)) & 1073741823)), ((((C0[(S0::K4 as usize) % 10] & 2147483647) + (C0[9] & 2147483647)) & 32767) * (usize::make(v20) & 32767)), G1, self);
        {
            let st35: String = String::from("one");
            println!("f3 by {}", st35.bytes().map(|b| b as u32).sum::<u32>());
        }
        E4::V0(v20)
    }

    fn f4(&mut self) -> Option<E4> {
        let v1: Result<u32, u8> = Err((Holder { f: |c2: u8| c2, n: 69u32 }).run(27u8));
        let v3: u32 = (((-19955877i32 >> (pick::<u32>(true, (*self).f0, 14u32) & 31)) >= 63i32)).into();
        let mut v4: [i32; 596] = [pick::<i32>(false, 37i32, 0x48i32); 596];
        let v5: u32 = (self.f0 ^ (pick((10155941037519674634u64 == 28), (v3 / (self.f0 | 1)), self.f0) << (call1(|c6| pick(C3[(v3 as usize) % 22], 91isize, 94isize), (S0::K4 as f32)) & 31)));
        let mut v7: usize = pick(('~').is_ascii_punctuation(), 2452326080usize, (if (G1 >= G1) { C0[(S0::K4 as usize) % 10] } else { C0[2] }));
        let mut v8: Result<bool, E5> = Ok(C3[(v5 as usize) % 22]);
        let mut v9: Option<char> = None;
        let mut v10: u64 = on_ref(&(call1(|c12| keep(|c13: i32| (match c13 { p14 @ -1732348191..=0x24 => E2::V0, -77_192_340 | 76 | 398064755 | 944_316_850 if (sub_u8(0x94u8, 134u8) >= ((68 & 127) + (8 & 127u8))) => E2::V3 { x0: (90 | 30), x1: 6903058780191897757i64, x2: (conv_err(c13) as i64) }, _ => E2::V3 { x0: (39u64 & 5), x1: (match G1 { _ => S0::K4 }), x2: S0::K4 } }))(v4[v7 % 596]), (36u8 as char))), |c11| ((pick((C3 < [first(&C3[..], C3[16]); 22]), 97u64, pick(C3[10], 10554917193640386290u64, 533552060634562378u64)) & 9223372036854775807u64) + ({ let b16: u64 = 7_529_110_042_589_972_662u64; (b16 ^ 17931733850496200758u64) } & 9223372036854775807)));
        println!("f4 {} {:E} {:?} {:>0}", (|c17: [i64; 2]| -> i32 { -1747999301i32 })([Val::val(&v3), S0::K4]), v3, G1, C3[(v3 as usize) % 22]);
        Some(E4::V0((1025 & 0x3f)))
    }

    fn f6(&mut self, a0: Option<u32>) -> S0 {
        let v1: i64 = (126i8).into();
        {
            let w2: Vec<Tw> = vec![Tw { a: Tk { id: 9 }, b: Tk { id: 10 }, n: 3 }, Tw { a: Tk { id: 11 }, b: Tk { id: 12 }, n: 6 }, Tw { a: Tk { id: 13 }, b: Tk { id: 14 }, n: 1 }];
            let w2k: Vec<Tk> = w2.into_iter().map(|w| w.a).collect();
            println!("f6 tw {:?}", w2k.iter().map(|t| t.id).collect::<Vec<u32>>());
        }
        {
            let mut w3: Vec<i64> = vec![81i64, 0xdi64, 16i64];
            println!("f6 it {:?}", w3.iter().map(|x4| { println!("f6 fx {:?}", x4); x4 }).map(|x5| { println!("f6 fx {:?}", x5); x5 }).skip(5).take(5).fold(-33i8, |x7, &x8| (x7 >> (925363499u32 & 7))));
        }
        let v9: i64 = build::<u64>((self.f0 % 1000));
        let mut v10: i64 = total(&C2[..]);
        S0 { f0: pick::<u32>(true, 19u32, self.f0) }
    }
}

fn main_body() {
    let r4: Result<Result<f32, i32>, E0> = f0([E4::V0(1548232442u32); 5], pick((' ' <= '\u{1F600}'), [(-657958.8f32 * -89.185f32); 3], [-86.948f32, (-485541.174f32 - 133009.441f32), 81.870f32]), Pair::new(0x3bi8, -1i8), ('b1: { if (23_488i16 == -3033) { break 'b1 call2(|c2: u64, c3: Option<f32>| C0[(c2 as usize) % 10], 71u64, None); } ((C0[7] | 2147483648) - (C0[(S0::K4 as usize) % 10] & 2147483647)) }), E2::V3 { x0: 1_152_921_504_606_846_977, x1: S0::K4, x2: 0x4d66787de7a53e53 });
    println!("f0 -> {:?}", r4);
    let v5 = E2::V3 { x0: 61u64, x1: pick(C3[(S0::K4 as usize) % 22], S0::K4, S0::K4), x2: top(3_948_295_922_269_601_221i64, S0::K4) };
    let r6: Result<isize, i32> = f1();
    println!("f1 -> {:?}", r6);
    let r7: Result<isize, i32> = f1();
    println!("f1 -> {:?}", r7);
    if ((!((15i8 % 11i8) != 0)) == (((C0[(S0::K4 as usize) % 10] << (pick::<usize>(C3[(S0::K4 as usize) % 22], 648_440_801usize, C0[3]) & 31)) % 2_147_483_648usize) == 0)) {
        let mut v8: u64 = 29;
    }
    let mut m9: [i32; 2] = [-2147483648i32, -14i32];
    let r10: (E0,) = (S0 { f0: (268_435_455u32 % 3u32) }).f2(&mut m9);
    println!("f2 -> {:?}", r10);
    let r11: (E0,) = (S0 { f0: 2097151 }).f2(&mut m9);
    println!("f2 -> {:?}", r11);
    let mut m12: S0 = S0 { f0: { let b13: u32 = 4294967294u32; (b13 ^ 1_851_043_798u32) } };
    let mut m14: [char; 2] = ['\0', keep(|c15: char| c15)('\u{ff}')];
    let r16: E4 = m12.f3(&m14[1..2], 101, (Ok(3540548739u32), pick(false, None, Some((m9[1] % -131_072i32))), Ok(C3[6])));
    println!("f3 -> {:?}", r16);
    let mut m17: [char; 6] = [pick(C3[12], m14[(S0::K4 as usize) % 2], m14[1]), m14[1], m14[1], m14[(S0::K4 as usize) % 2], m14[(S0::K4 as usize) % 2], m14[1]];
    let r19: E4 = m12.f3(&m17[1..2], (<u8 as Make>::make(52601) % 64u8), (keep(|c18: Result<u32, &'static str>| -> Result<u32, &'static str> { c18 })(Ok(1u32)), Some(first(&m9[..], m9[(S0::K4 as usize) % 2])), Ok(C3[(S0::K4 as usize) % 22])));
    println!("f3 -> {:?}", r19);
    let mut k20: u32 = 0;
    let v22: u64 = 'l21: loop {
        k20 += 1;
        if k20 > 6 {
            break 'l21 (89u64 / 2_147_483_648u64);
        }
        let mut o23: Option<u32> = Some(2);
        while let Some(n24) = o23 {
            o23 = if n24 == 0 { None } else { Some(n24 - 1) };
            if let E4::V0(p25 @ 2..=76) = r19 {
                let v26: u32 = (199u8).into();
                let mut v27: Option<i8> = Some((match r10 { (E0::V0 { x0: p28 @ i32::MIN..=0x446c2eb0i32 },) => -3i8, w29 => 1i8 }));
                match (C0[(v26 as usize) % 10]).is_power_of_two() {
                    true => {
                        let mut o30: Option<u32> = Some(0);
                        while let Some(n31) = o30 {
                            o30 = if n31 == 0 { None } else { Some(n31 - 1) };
                            let v5: u64 = (((|c33: (usize, u32, u64)| -> u64 { u64::from(call0(move || C3[(S0::K4 as usize) % 22])) })((compose(|c34| C3[4], |c35| -> usize { 54usize }, 1_884_517_278usize), 83u32, 1u64)) | 0x8000000000000000u64) - (91u64 & 0b111111111111111111111111111111111111111111111111111111111111111u64));
                            let mut v36: u16 = ((1u16 | 32768u16) - (once1(move |c37: i64| 27642u16, S0::K4) & 32767));
                            {
                                let t38 = Tk { id: 15 };
                                let t39 = Tk { id: 16 };
                                let cl41 = || t38.id + t39.id;
                                if (m9[(v5 as usize) % 2] < m9[(n31 as usize) % 2]) {
                                    println!("main tk {}", call_once(cl41));
                                }
                                println!("main tk end");
                            }
                            {
                                let mut a42: E2 = E2::V3 { x0: 88, x1: S0::K4, x2: S0::K4 };
                                let mut cl44 = || { a42 = a42; };
                                cl44();
                                cl44();
                                println!("main acc {:?}", a42);
                            }
                        }
                    }
                    false => {
                        let mut v45: i16 = C2[1];
                    }
                }
            }
            let mut v46: [i8; 2] = [-127i8, pick(false, 57i8, 93i8)];
        }
        let v47: bool = (v5 > compose(|c48| -> u64 { (18_224_588_154_807_467_444u64).rem_euclid(17886241197972637646u64 | 1) }, |c49| ('b50: { if (C3[(S0::K4 as usize) % 22] & C3[(S0::K4 as usize) % 22]) { break 'b50 E2::V2(C2[(S0::K4 as usize) % 8], 75i32, 889973.59f32); } E2::V2(call0(|| C2[(S0::K4 as usize) % 8]), <i32 as Make>::make(20421), (-9i32 as f32)) }), v5));
    };
    let mut m51: S0 = S0 { f0: u32::make(76979) };
    let r52: Option<E4> = m12.f4();
    println!("f4 -> {:?}", r52);
    let v53: Option<E4> = m12.f4();
    let r54: ([i32; 5],) = f5(Pair { a: pick(C3[(k20 as usize) % 22], Pair { a: 18u16, b: 2765u16 }, Pair { a: (93u8 as u16), b: 88u16 }), b: pick::<Pair<u16>>(C3[2], Pair { a: pick(C3[(v22 as usize) % 22], 15_067u16, 43847u16), b: 0b100110011000u16 }, Pair { a: pick(C3[2], 8u16, 23u16), b: 26u16 }) });
    println!("f5 -> {:?}", r54);
    match G1 {
        _ if C3[(k20 as usize) % 22] => {}
        Some(_) => {
            let mut v55: i8 = twice(|c56: i8| (6i8 << (((C0[(v22 as usize) % 10]).min(C0[9]) << ((!c56) & 31)) & 7)), ('b57: { if (C3 == on_ref(&([<i32 as From<u8>>::from(0u8), call0(|| r54.0[(k20 as usize) % 5]), mul_i32(m9[(S0::K4 as usize) % 2], m9[0]), m9[(k20 as usize) % 2]]), |c58| C3)) { break 'b57 2i8; } i8::make(15008) }));
            {
                let mut dq59: VecDeque<i32> = VecDeque::new();
                println!("main dq {:?}", dq59.pop_front());
                println!("main dq {:?}", dq59.pop_back());
                println!("main dq {:?}", dq59.pop_front());
                dq59.push_front(16i32);
                println!("main dq {:?}", dq59.iter().rev().collect::<Vec<&i32>>());
                println!("main dq {:?} {} {}", dq59, dq59.is_empty(), dq59.contains(&-37i32));
            }
        }
        _ => {}
    }
    let r61: S0 = m12.f6(Some(twice(|c60| 24u32, k20)));
    println!("f6 -> {:?}", r61);
    {
        let dv63: i64 = (S0::K4) & 0xfff;
        let mut dw62: Box<dyn DyShape> = Box::new(DyLoud { id: 1017, v: dv63 });
        let dv64: i64 = ((23i16 as i64)) & 0xfff;
        dw62.bump(dv64);
        println!("main dw {}", dw62.area());
        let dv65: i64 = (<S0 as Val>::twice(&m51)) & 0xfff;
        dw62 = Box::new(DyLoud { id: 1018, v: dv65 });
        println!("main dw {}", dw62.name());
    }
    let r66: u64 = (56u64 % 9007199254740992u64);
    println!("main rem {} {}", r66, r66 == 0);
}

use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::fs::{self, File};

fn io_args() {
    let args: Vec<String> = std::env::args().collect();
    println!("args {} {:?}", args.len(), &args[1..]);
    println!("nth {:?} {:?}", std::env::args().nth(1), std::env::args().nth(2));
}

fn io_stdin() -> io::Result<()> {
    let mut s1 = String::new();
    let n = io::stdin().read_line(&mut s1)?;
    println!("rl {} {:?} {:?}", n, s1, s1.trim_end());
    let mut s2 = String::new();
    let n = io::stdin().read_line(&mut s2)?;
    println!("rl {} {:?} {:?}", n, s2, s2.trim_end());
    for (i, line) in io::stdin().lines().enumerate() {
        let line = line?;
        match line.trim().parse::<i64>() { Ok(v) => println!("ln {} int {}", i, v), Err(e) => println!("ln {} {:?} {}", i, line, e) }
    }
    Ok(())
}

fn io_fs() -> io::Result<()> {
    fs::write("f3.txt", "tab\there")?;
    fs::remove_file("f3.txt")?;
    match fs::read_to_string("f3.txt") {
        Ok(t) => println!("still {:?}", t),
        Err(e) => println!("gone {} | {:?} | {:?}", e, e, e.kind()),
    }
    fs::write("f3.txt", "12\n-3\nx\n")?;
    fs::remove_file("f3.txt")?;
    match fs::read_to_string("f3.txt") {
        Ok(t) => println!("still {:?}", t),
        Err(e) => println!("gone {} | {:?} | {:?}", e, e, e.kind()),
    }
    fs::write("f3.txt", "12\n-3\nx\n")?;
    Ok(())
}

fn io_open(p: &str) -> io::Result<String> {
    let mut s = String::new();
    File::open(p)?.read_to_string(&mut s)?;
    Ok(s)
}

fn io_err() {
    match io_open("") {
        Err(e) => println!("e {:?}", e),
        Ok(s) => println!("ok {:?}", s),
    }
    println!("rm {:?}", fs::remove_file("missing.txt").is_err());
}

fn main() -> io::Result<()> {
    main_body();
    io_fs()?;
    io_err();
    io_stdin()?;
    io_args();
    println!("err out");
    File::open("no_such_dir/x")?;
    Ok(())
}
