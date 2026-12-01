//@ milestone: M6
// G185: From<&[T]> for Vec<T> (alloc's: each element cloned, capacity
// exactly len), by From::from and by Into, for Copy and non-Copy T.
// (`bytes[..3].into()` without the `&` needs S's G151.)
fn main() {
    let line = "key=value";
    let v: Vec<u8> = (&line.as_bytes()[..3]).into();
    let w = Vec::from(&[1i32, 2][..]);
    let names = [String::from("a"), String::from("bc")];
    let n: Vec<String> = Vec::from(&names[1..]);
    let e: Vec<char> = (&['x'][..0]).into();
    println!("{:?} {:?} {:?} {:?}", v, w, n, e);
    println!("{} {} {} {}", v.capacity(), w.capacity(), n.capacity(), e.capacity());
}
