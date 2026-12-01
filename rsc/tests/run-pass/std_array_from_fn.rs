//@ milestone: M6
//@ std-lite: oracle-only
// G211 (g3-gaps d02): std::array::from_fn, the length from the expected
// type and by turbofish, cb(i) once per index in order, non-Copy items,
// N = 0, a ZST, nested; and TryFromSliceError at std::array's path.
use std::array;

fn main() {
    let a: [usize; 5] = std::array::from_fn(|i| i * 10);
    let b = std::array::from_fn::<u8, 3, _>(|i| i as u8 + 1);
    println!("{:?} {:?}", a, b);

    let mut order = Vec::new();
    let s: [String; 3] = array::from_fn(|i| {
        order.push(i);
        format!("s{}", i)
    });
    println!("{:?} {:?}", s, order);

    let e: [u32; 0] = array::from_fn(|_| unreachable!());
    let z: [(); 2] = array::from_fn(|_| ());
    println!("{:?} {:?}", e, z);

    let grid: [[usize; 3]; 2] = array::from_fn(|r| array::from_fn(|c| r * 3 + c));
    println!("{:?}", grid);

    let err: Result<[u8; 2], array::TryFromSliceError> = <[u8; 2]>::try_from(&b[..]);
    println!("{:?}", err.is_err());
}
