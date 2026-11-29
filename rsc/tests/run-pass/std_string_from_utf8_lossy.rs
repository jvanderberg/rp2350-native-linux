//@ milestone: M6
// String::from_utf8_lossy: one U+FFFD per maximal invalid subpart, as
// rustc's (rsc's returns a String; rustc's Cow prints the same).
fn show(b: &[u8]) {
    let s = String::from_utf8_lossy(b);
    println!("{:?} {}", s, s.len());
}
fn main() {
    show(b"plain");
    show(b"");
    show(&[0x61, 0xff, 0x62]);
    show(&[0xe2, 0x82]);
    show(&[0xe2, 0x82, 0x41, 0xf0, 0x9f, 0xa6, 0x80, 0xc0, 0x80]);
    show(&[0xed, 0xa0, 0x80, 0x7a]);
    show(&[0xf4, 0x90, 0x80, 0x80, 0xce, 0xbb]);
}
