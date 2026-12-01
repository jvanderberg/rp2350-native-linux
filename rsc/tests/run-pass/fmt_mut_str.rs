//@ milestone: M6
// A `&mut str` formatted (Display, Debug, a width), as encode_utf8's and
// make_ascii_uppercase's results are: the debug build's IR check had
// rejected it (the runtime's `&str` argument given a `&mut str`).
fn main() {
    let mut s = String::from("héllo");
    let m: &mut str = s.as_mut_str();
    m.make_ascii_uppercase();
    println!("{} {:?} [{:>8}]", m, m, m);
    let mut b = [0u8; 4];
    let e = 'ß'.encode_utf8(&mut b);
    println!("{}|{:?}", e, e);
}
