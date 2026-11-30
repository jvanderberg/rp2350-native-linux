//@ milestone: M6
// G3 (plan 3.9): `impl<T, const N: usize> Tr for [T; N]`, N a length in
// types only: each N its own instance; a method calling another of the
// impl passes its own N on; a trait argument `[T; N]` picks its impl.
trait Sum {
    fn total(&self) -> i64;
    fn count(&self) -> usize;
    fn mean(&self) -> i64 { self.total() / self.count() as i64 }
}
impl<T: Copy + Into<i64>, const N: usize> Sum for [T; N] {
    fn total(&self) -> i64 {
        let mut s = 0;
        for x in self.iter() {
            s += (*x).into();
        }
        s
    }
    fn count(&self) -> usize { self.len() }
}
trait Name { fn name(&self) -> String; }
impl<const N: usize> Name for [u8; N] {
    fn name(&self) -> String { format!("bytes{}:{}", self.len(), self.count()) }
}
trait FromArr<A> { fn from_arr(a: A) -> Self; }
impl<T, const N: usize> FromArr<[T; N]> for Vec<T> {
    fn from_arr(a: [T; N]) -> Vec<T> {
        let mut v = Vec::new();
        for x in a {
            v.push(x);
        }
        v
    }
}
fn main() {
    println!("{} {} {}", [1i32, 2, 3].total(), [7u8; 5].count(), [2u8, 4, 9].mean());
    println!("{} {}", [1u8, 2].name(), [0u8; 4].name());
    let v: Vec<String> = FromArr::from_arr([String::from("a"), String::from("b")]);
    let w = <Vec<i32> as FromArr<[i32; 3]>>::from_arr([4, 5, 6]);
    println!("{:?} {:?} {}", v, w, Vec::<u8>::from_arr([1u8; 0]).len());
}
