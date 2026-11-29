struct S0 {
    f2: bool,
}
struct S1 {
    f0: (u8, i32, u64),
}
struct D0 {
    id: u32,
    v: i64,
}
enum M1 {
}
struct Pair<T> {
    a: T,
    b: T,
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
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
impl Val for i8 {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
    }
}
impl Val for u8 {
    fn val(&self) -> i64 {
        (*self as i64) & 0xffff_ffff
    }
}
impl Make for u16 {
    fn make(n: u32) -> u16 {
        n as u16
    }
}
static G1: [u8; 27] = [0x97u8; 27];
const C2: [i32; 40] = [1_630_105_192i32; 40];
impl S1 {
    const K3: i8 = 69;
}
fn f0(a0: &(bool, f64, i16), a1: D0, a2: Pair<i64>) -> i32 {
    let mut v1: u32 = std::cmp::min(a1.id, 2312457155u32);
    (C2[(v1 as usize) % 40]).min(C2[(S1::K3 as usize) % 40])
}
fn f1(a0: &[u32], a1: &[[i32; 3]]) -> u16 {
    8985
}
impl S0 {
    fn f2(&self, a0: &[S1], a1: &mut [u64; 4], a2: &M1) -> Option<[bool; 5]> {
        let mut v4: u64 = (0xfffffffeusize as u64);
        let mut v5: i8 = 63i8;
        fn l7(x0: u8) -> usize {
            pick::<usize>((u16::make(94590) != f1(&[721_464_576u32, 53u32], &[(if false { [pick(true, -1_045_401_649i32, C2[(x0 as usize) % 40]), (C2[(x0 as usize) % 40] | C2[13]), C2[(S1::K3 as usize) % 40]] } else { [(C2[(S1::K3 as usize) % 40] & C2[(x0 as usize) % 40]), f0(&(true, -34.118f64, 27i16), D0 { id: 6, v: both(&S1::K3, &x0) }, Pair { a: -4146923502035927227i64, b: 8952500312538568683i64 }), C2[33]] }), pick(false, [C2[6]; 3], [C2[(S1::K3 as usize) % 40]; 3])])), 0x5usize, 0x63usize)
        }
        Some([v5.cmp(&v5).is_gt(), (v4 >= a0[(S1::K3 as usize) % a0.len()].f0.2), self.f2, (G1[(S1::K3 as usize) % 27] < a0[(v5 as usize) % a0.len()].f0.0), self.f2])
    }
}
fn main() {
}
