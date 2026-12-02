//@ rank: 3
//@ item: as_bytes, String::from_utf8, std::str::from_utf8
//@ src: std
fn main() {
    let s = "héllo";
    let b = s.as_bytes();
    println!("{:?} {}", b, b.len());
    let v = vec![104, 105];
    let t = String::from_utf8(v).unwrap();
    println!("{t}");
    let bad = String::from_utf8(vec![0xff, 0x00]);
    println!("{}", bad.is_err());
    let u = std::str::from_utf8(&b[0..1]).unwrap();
    println!("{u} {}", String::from_utf8_lossy(&[104, 0xff]));
}
