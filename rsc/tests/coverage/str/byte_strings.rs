//@ rank: 3
//@ item: b"abc" and b'a'
//@ src: RBE 2.1
fn main() {
    let bs: &[u8; 3] = b"abc";
    let b = b'z';
    println!("{:?} {} {}", bs, b, bs[0]);
    let escaped = b"\x41\n";
    println!("{:?}", escaped);
    for &x in b"hi" { print!("{} ", x as char); }
    println!();
}
