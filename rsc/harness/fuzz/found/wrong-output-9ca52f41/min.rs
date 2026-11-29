enum E2 {
    V0 { x0: i8, x1: u16 },
    V1 { x0: i32 },
}
struct D0 {
    id: u32,
    v: usize,
}
impl Drop for D0 {
    fn drop(&mut self) {
        println!("drop D0 {} {}", self.id, self.v);
    }
}
struct Pair<T> {
    a: T,
    b: T,
}
impl<T: Copy> Pair<T> {
    fn new(a: T, b: T) -> Self {
        Pair { a, b }
    }
}
trait Val {
    fn val(&self) -> i64;
    fn twice(&self) -> i64 {
        self.val() + self.val()
    }
}
fn both<A: Val, B: Val>(a: &A, b: &B) -> i64 {
    a.val() + b.twice()
}
trait Make {
    fn make(n: u32) -> Self;
}
impl Val for i32 {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
    }
}
impl Make for u16 {
    fn make(n: u32) -> u16 {
        n as u16
    }
}
const C1: [i8; 29] = [89i8; 29];
fn f2(mut a0: i64, a1: &mut [i64], a2: &[u8], a3: &mut Pair<i8>) -> [usize; 3] {
    [2_281_173_667usize; 3]
}
fn f3(a0: Option<D0>, a1: Result<i16, &'static str>, a2: Pair<E2>, a3: &u16) -> Result<u32, &'static str> {
    let v1: D0 = D0 { id: 7, v: 0usize };
    let mut v2: D0 = v1;
    v2.v &= v2.v;
    match a0 {
        Some(p4) => {
                    match a1 {
                        Ok(-7943 | 1i16 | 95 | 20493) => {
                            let mut v13: D0 = v2;
                        }
                        w8 => {}
                    }
        }
        None => {
        }
    }
    Ok(0xa572117cu32)
}
fn main() {
    let mut m1: i32 = 2_004_521_866;
    let mut m3: [i64; 3] = [35i64; 3];
    let mut m5: i32 = m1;
    let mut m7: [i64; 6] = [44i64, m3[(m1 as usize) % 3], m3[2], m3[1], m3[(m5 as usize) % 3], 9223372036854775806i64];
    let mut m10: [i64; 3] = [m7[(m5 as usize) % 6], m3[2], 84i64];
    let mut m11: [u8; 5] = [52u8; 5];
    let mut m12: Pair<i8> = Pair::new(C1[(m5 as usize) % 29], C1[(m5 as usize) % 29]);
    let r13: [usize; 3] = f2(both(&m5, &m5), &mut m10, &[m11[2], m11[(m1 as usize) % 5], m11[(m5 as usize) % 5]], &mut m12);
    let mut m21: u16 = u16::make(63408);
    let r22: Result<u32, &'static str> = f3(Some(D0 { id: 19, v: r13[(m5 as usize) % 3] }), Ok(-4386i16), Pair { a: E2::V0 { x0: C1[(m1 as usize) % 29], x1: m21 }, b: E2::V1 { x0: m1 } }, &m21);
}
