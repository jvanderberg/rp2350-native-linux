//@ milestone: M6
// G153: an impl's const parameter as a value (`N`, `0..N`, `N * 2`, a
// match guard) and as a repeat count (`[x; N]`), two of them on nested
// arrays (A's g3-gaps a01, a02, e02).
trait Size { fn size(&self) -> usize; fn twice(&self) -> usize; }
impl<T, const N: usize> Size for [T; N] {
    fn size(&self) -> usize { N }
    fn twice(&self) -> usize { let k = N * 2; if N > 3 { k + 100 } else { k } }
}
trait Doubled { fn doubled(&self) -> Self; }
impl<const N: usize> Doubled for [i32; N] {
    fn doubled(&self) -> Self {
        let mut out = [0; N];
        for i in 0..N { out[i] = self[i] * 2; }
        out
    }
}
trait Transpose { type Out; fn t(&self) -> Self::Out; }
impl<T: Copy + Default, const R: usize, const C: usize> Transpose for [[T; C]; R] {
    type Out = [[T; R]; C];
    fn t(&self) -> [[T; R]; C] {
        let mut o = [[T::default(); R]; C];
        for r in 0..R { for c in 0..C { o[c][r] = self[r][c]; } }
        o
    }
}
trait Kind { fn kind(&self) -> &'static str; }
impl<const N: usize> Kind for [u8; N] {
    fn kind(&self) -> &'static str {
        match self.len() { n if n == N && N == 0 => "empty", 1 => "one", _ => "many" }
    }
}
fn main() {
    println!("{} {} {} {}", [1, 2, 3].size(), [0u8; 7].size(), ['x'; 0].size(), [1u64; 5].twice());
    println!("{} {}", [1, 2].twice(), [(); 4].size());
    println!("{:?} {:?}", [1, 2, 3].doubled(), [7; 0].doubled());
    println!("{:?}", [[1, 2, 3], [4, 5, 6]].t());
    println!("{:?}", [[b'a'; 1]; 2].t());
    println!("{} {} {}", [0u8; 0].kind(), [1u8].kind(), [1u8, 2].kind());
}
