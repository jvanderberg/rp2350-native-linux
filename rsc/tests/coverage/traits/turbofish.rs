//@ rank: 2
//@ item: parse::<i32>(), collect::<Vec<_>>(), size_of::<T>(), f::<T>()
//@ src: std
fn ident<T>(x: T) -> T { x }
fn zero<T: Default>() -> T { T::default() }
fn main() {
    let a = "5".parse::<i32>().unwrap();
    let b = (1..4).collect::<Vec<_>>();
    let c = std::mem::size_of::<u64>();
    let d = ident::<f32>(1.5);
    let e = zero::<String>();
    let f = Vec::<u8>::with_capacity(2);
    println!("{a} {:?} {c} {d} [{e}] {}", b, f.len());
}
