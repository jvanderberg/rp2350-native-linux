//@ milestone: M6
// G193: an integer literal for `T: Into<Option<u32>>`: the blanket
// `impl<T, U: From<T>> Into<U> for T` gives `Option<u32>: From<{integer}>`,
// whose one impl (`From<T> for Option<T>`) makes it u32, as rustc
trait Show {
    fn show(&self) -> u64;
}
impl<T: Into<u64> + Copy> Show for T {
    fn show(&self) -> u64 {
        (*self).into() * 2
    }
}
fn opt<T: Into<Option<u32>>>(x: T) -> u32 {
    x.into().unwrap_or(0)
}
fn opt8<T: Into<Option<u8>>>(x: T) -> u8 {
    x.into().map_or(0, |v| v.wrapping_add(250))
}
fn main() {
    println!("{}", opt(7));
    println!("{}", opt(None));
    println!("{}", opt8(9));
    let n = 4_000_000_000;
    println!("{}", opt(n));
    println!("{}", 21u8.show());
}
