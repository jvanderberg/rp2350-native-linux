//@ rank: 2
//@ item: fn sum<const N: usize>(a: [i32; N]), impl<const N: usize>
//@ src: std
//@ by-design: const generics
fn sum<const N: usize>(a: [i32; N]) -> i32 {
    a.iter().sum()
}
struct Buf<const N: usize> { data: [u8; N] }
impl<const N: usize> Buf<N> {
    fn cap(&self) -> usize { N }
}
fn main() {
    let b = Buf::<4> { data: [0; 4] };
    println!("{} {} {} {}", sum([1, 2, 3]), sum([5; 10]), b.cap(), b.data.len());
}
