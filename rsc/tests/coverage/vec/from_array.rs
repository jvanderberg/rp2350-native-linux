//@ rank: 2
//@ item: `Vec::from([..])`, `[..].into()` as a Vec, `Box<[T]>::from([..])` (G3)
//@ src: std
fn main() {
    let v = Vec::from([3, 1, 2]);
    let w: Vec<&str> = ["a", "b"].into();
    let b: Box<[u8]> = Box::from([1u8, 2]);
    println!("{:?} {:?} {:?} {}", v, w, b, v.len() + w.len() + b.len());
}
