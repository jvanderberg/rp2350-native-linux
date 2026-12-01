//@ milestone: M6
// G209: a const parameter on a fn: given by turbofish (`len::<3>()`, a
// const parameter of the caller's own), or decided by an argument's array
// type or by the expected type of the result.
fn len<const N: usize>() -> usize {
    N
}

fn first<T: Copy, const N: usize>(a: [T; N]) -> T {
    a[0]
}

fn zeros<const N: usize>() -> [u8; N] {
    [0; N]
}

fn sum<const N: usize>(a: [u32; N]) -> u32 {
    let mut s = 0;
    for i in 0..N {
        s += a[i];
    }
    s
}

fn twice<const N: usize>(a: [u32; N]) -> u32 {
    // the caller's N, passed on
    sum::<N>(a) + len::<N>() as u32
}

fn pad<const N: usize>(x: u8) -> [u8; N] {
    let mut a = zeros();
    a[0] = x;
    a
}

fn main() {
    println!("{} {}", len::<3>(), first([7u8, 8]));
    let z: [u8; 4] = zeros();
    println!("{:?}", z);
    println!("{}", sum([1, 2, 3, 4, 5]));
    println!("{}", twice([10, 20]));
    let p: [u8; 5] = pad(9);
    println!("{:?} {}", p, p.len());
    let w = zeros::<2>();
    println!("{:?} {}", w, first(["a", "b", "c"]));
}
