//@ milestone: M6
// G58: a byte-string literal in a const or static (huffman's base64
// table): `&[u8; N]`, or `&[u8]` where a slice is expected.
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const S: &[u8] = b"xyz\n\x01";
static T: &[u8; 3] = b"abc";
fn enc(v: &[u8]) -> String {
    let mut s = String::new();
    let mut i = 0;
    while i + 3 <= v.len() {
        let n = (v[i] as usize) << 16 | (v[i + 1] as usize) << 8 | v[i + 2] as usize;
        i += 3;
        for k in 0..4 { s.push(B64[(n >> (18 - 6 * k)) & 63] as char); }
    }
    s
}
fn main() {
    println!("{} {} {} {}", B64[0] as char, B64[63] as char, S.len(), T[1]);
    println!("{:?} {}", S, enc(b"Man"));
}
