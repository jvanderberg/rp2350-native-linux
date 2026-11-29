//@ max-text: 19020
struct S1 {
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct S3(u32, (f32, u8), [char; 3]);
#[derive(Clone, Copy, Debug, PartialEq)]
enum E0 {
    V0(i32, f64, i32),
    V3,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum E2 {
    V0,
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
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}
trait Make {
    fn make(n: u32) -> Self;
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
impl Make for i64 {
    fn make(n: u32) -> i64 {
        n as i64
    }
}
impl S1 {
    const K0: u16 = 45_978;
}
fn add_u32(a: u32, b: u32) -> u32 {
    if a > u32::MAX - b { a } else { a + b }
}
fn f0(mut a0: Option<S3>) -> (Pair<i64>, f64, E2) {
    let v1: i8 = (-25555i16 as i8);
    let mut v6: usize = pick::<usize>((i32::make(58152) >= 33), 2147483648usize, 25usize);
    let mut v7: u32 = pick::<u32>(true, { let b8: u32 = 0b110101u32; b8 }, add_u32(3414326341u32, 1));
    let mut k9: u32 = 0;
    let v10: u32 = loop {
        k9 += 1;
        if k9 > 6 {
            break k9;
        }
        let mut k16: u32 = 0;
        let v18: f64 = 'l17: loop {
            k16 += 1;
            if k16 > 4 {
                break 'l17 pick((a0 != a0), (--578577.669f64), (--243694.859f64));
            }
            let mut k19: u32 = 0;
            let v21: i32 = 'l20: loop {
                k19 += 1;
                if k19 > 2 {
                    break 'l20 { let b22: i32 = { let b23: i32 = 32767; b23 }; b22 };
                }
                let v11: [bool; 459] = pick((match v6 { 0usize => true, _ => false }), [(!(45u64 > 10100297041193335904)); 459], [true; 459]);
                let mut v27: [f32; 3] = pick((' ' != '9'), [0.3f32, (-4294967296.0f32), (if (2097152u32 != pick::<u32>((match v7 { 39 => true, _ => false }), 4011406479u32, pick(v11[(S1::K0 as usize) % 459], k16, k16))) { 112537.0f32 } else { -6.577f32 })], [(match k16 { 0..134_217_728 if (v11 == pick::<[bool; 459]>(v11[(k9 as usize) % 459], [v11[(v1 as usize) % 459]; 459], [(779i16 >= -31696); 459])) => -902113.8f32, 67u32 => 389166.665f32, 53 | 78 | 1_402_245_909 => 6.981f32, w34 => 6.76e-20f32 }), -13.4f32, pick::<f32>((156u8 == 21), (if ({ let b36: u8 = 95u8; b36 } != 81) { (S1::K0 as f32) } else { 891278.62f32 }), (if v11[(v7 as usize) % 459] { 3.41e8f32 } else { 965122.998f32 }))]);
            };
        };
    };
    let v77: Result<[bool; 5], E0> = Ok([(v7 == pick((!(19u64 != 0)), k9, pick(true, v10, v7))), true, (a0 == a0), true, (1073741823 == (!pick((!false), <i32 as Make>::make(34529), 1_854_350_483i32)))]);
    (Pair::new(i64::make(56899), 2147483647), ((match v77 { Err(E0::V0(p80, p81, 2060124379)) => p81, Err(E0::V3) => (89.530f32 as f64), Ok(_) => 697627.9f64, Err(p82) => -440525.62f64, Err(E0::V3) => pick::<f64>(false, 1e10f64, -248795.0f64), w83 => (match w83 { Ok(_) if (<i16 as Make>::make(1015) == 63i16) => 256133.59f64, w84 => 0.1f64 }) }) as f64), E2::V0)
}
fn main() {
}
