//@ milestone: M6
// G227: char::encode_utf8 into a buffer (mc-rs's), 1 to 4 bytes, the
// &mut str it returns (written through), and a buffer longer than needed.
fn main() {
    let mut b = [0u8; 4];
    let s = 'é'.encode_utf8(&mut b);
    println!("{} {:?}", s, s.as_bytes());
    for c in ['a', 'ß', '€', '🦀', '\u{7F}', '\u{80}', '\u{FFFF}', '\u{10000}'] {
        let mut buf = [0xFFu8; 6];
        let n = c.encode_utf8(&mut buf).len();
        println!("{:?} {} {:?} {}", c, n, buf, n == c.len_utf8());
    }
    let mut out = Vec::new();
    for c in "hé🦀".chars() {
        let mut t = [0u8; 4];
        out.extend_from_slice(c.encode_utf8(&mut t).as_bytes());
    }
    println!("{:?} {}", out, String::from_utf8(out.clone()).unwrap());
    let mut m = [0u8; 2];
    let r = 'x'.encode_utf8(&mut m);
    r.make_ascii_uppercase();
    println!("{:?}", m);
}
