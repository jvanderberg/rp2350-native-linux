//@ milestone: M6
// B-hunt (G150, G152): slice try_into to arrays and u16 bytes, str slices into String, around borrows of the buffer
use std::convert::TryInto;
struct Hdr<'a> { magic: [u8; 4], body: &'a [u8] }
fn parse(buf: &[u8]) -> Option<Hdr<'_>> {
    let magic: [u8; 4] = buf.get(..4)?.try_into().ok()?;
    let len = u16::from_le_bytes(buf[4..6].try_into().unwrap()) as usize;
    Some(Hdr { magic, body: &buf[6..6 + len] })
}
fn words(line: &str) -> Vec<String> { line.split(' ').map(|w| w[..].into()).collect() }
fn main() {
    let mut data = vec![b'R', b'I', b'F', b'F', 3, 0, 7, 8, 9, 10];
    let h = parse(&data).unwrap();
    println!("{:?} {:?}", h.magic, h.body);
    let n = h.body.len();
    data.push(n as u8);
    let a: [u8; 2] = data[data.len() - 2..].try_into().unwrap();
    println!("{:?} {}", a, data.len());
    let s = String::from("ab cd");
    let w = words(&s);
    let first: String = s[..2].into();
    println!("{:?} {}", w, first);
    let v = vec![1, 2, 3];
    let sl = &v[..];
    println!("{} {}", sl.len(), v == [1, 2, 3]);
}
