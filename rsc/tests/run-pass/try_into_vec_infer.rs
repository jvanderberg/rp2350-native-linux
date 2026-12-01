//@ milestone: M6
// G218: `Vec::new().try_into()` and `Vec::from([1, 2]).try_into()` into an
// array: the element type comes from the one TryFrom impl that may apply
// (TryFrom's blanket `U: Into<T>` can't: nothing gives `[T; N]: From<Vec<_>>`),
// through TryInto's blanket impl too.
use std::convert::{TryFrom, TryInto};

fn main() {
    let e: [u8; 0] = Vec::new().try_into().unwrap();
    let f: [u16; 2] = Vec::from([1, 2]).try_into().unwrap();
    println!("{:?} {:?}", e, f);
    let g = <[u16; 2]>::try_from(Vec::from([3, 4])).unwrap();
    let h: [u8; 1] = TryFrom::try_from(Vec::new()).unwrap_or([5]);
    let v = Vec::new();
    let k = <[u32; 0]>::try_from(v).unwrap();
    println!("{:?} {:?} {:?}", g, h, k);
    let bad: Result<[i64; 3], _> = vec![1, 2].try_into();
    println!("{:?}", bad);
}
