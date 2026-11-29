struct S0(Pair<f32>, Pair<u64>, (bool, u32), Pair<i8>, usize);
struct D0 {
    id: u32,
    v: bool,
}
struct D1 {
    id: u32,
    v: i32,
}
impl Drop for D1 {
    fn drop(&mut self) {
        println!("drop D1 {} {}", self.id, self.v);
    }
}
struct D2 {
    id: u32,
    v: usize,
}
struct H1 {
    g0: Option<D2>,
    g1: Option<D0>,
}
enum M0 {
    B(u32),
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
fn f0(mut a0: S0, a1: H1) {
    let v1: u32 = 2147483647;
    let mut v3: D1 = D1 { id: 1, v: -1_017_163_201i32 };
    v3.id = 3613004124u32;
    let mut v5: M0 = M0::B(73);
        match v5 {
            M0::B(p12) => {
                    match (i16::make(v1) as u64) {
                        8 => {
                            drop(v3);
                        }
                        _ => {}
                    }
            }
        }
}
fn main() {
    f0(S0(Pair { a: 0.5f32, b: -0.0f32 }, Pair { a: u64::MAX, b: 1053063592056322225u64 }, (pick::<bool>(true, false, false), 1722588221u32), Pair::new(27i8, 38i8), pick::<usize>(true, 1_073_741_823usize, 4294967294usize)), H1 { g0: Some(D2 { id: 62, v: 129 }), g1: Some(D0 { id: 63, v: false }) });
}
