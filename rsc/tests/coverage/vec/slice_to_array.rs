//@ rank: 2
//@ item: `<[T; N]>::try_from(&slice)`, `slice.try_into()` into an array (G3)
//@ src: std
use std::convert::TryInto;
fn main() {
    let bytes = [1u8, 2, 3, 4, 5];
    let head: [u8; 4] = bytes[..4].try_into().unwrap();
    println!("{:?} {}", head, u32::from_le_bytes(head));
    let bad: Result<[u8; 2], _> = bytes[..3].try_into();
    println!("{}", bad.is_err());
    let v = vec![7, 8];
    let pair = <[i32; 2]>::try_from(&v[..]).unwrap();
    println!("{:?}", pair);
}
