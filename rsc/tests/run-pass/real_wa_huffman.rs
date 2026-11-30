//@ milestone: M6
// WORKAROUND COPY of tests/ports/huffman.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, R1 = 3.7.4, P3 = G39, P5 = G37, P22 = G58, P23 = G60, P46 = G96, P47 = G97.
// Remove it when tests/ports/huffman.rs passes as written.
// huffman: compress stdin with a Huffman code and back. Byte frequencies
// in a [u32; 256], a tree of Box'd enum nodes built with a sorted Vec as
// the queue, canonical code lengths, a BitWriter/BitReader over Vec<u8>,
// a self-describing container (header with lengths, then base64 armour),
// and a decoder that checks everything round trips.
use std::io::{self, Read};

#[derive(Debug)]
enum Node {
    Leaf { byte: u8, weight: u32 },
    Inner { weight: u32, left: Box<Node>, right: Box<Node> },
}

impl Node {
    fn weight(&self) -> u32 {
        match self {
            Node::Leaf { weight, .. } | Node::Inner { weight, .. } => *weight,
        }
    }

    fn lengths(&self, depth: u8, out: &mut [u8; 256]) {
        match self {
            Node::Leaf { byte, .. } => out[*byte as usize] = depth.max(1),
            Node::Inner { left, right, .. } => {
                left.lengths(depth + 1, out);
                right.lengths(depth + 1, out);
            }
        }
    }
}

fn build_tree(freq: &[u32; 256]) -> Option<Node> {
    // The "queue": kept sorted by (weight, order) descending, pop the back.
    let mut queue: Vec<(u32, u32, Node)> = freq
        .iter()
        .enumerate()
        .filter(|(_, &w)| w > 0)
        .map(|(b, &w)| (w, b as u32, Node::Leaf { byte: b as u8, weight: w }))
        .collect();
    let mut order = 256;
    while queue.len() > 1 {
        queue.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
        let (_, _, a) = queue.pop().unwrap();
        let (_, _, b) = queue.pop().unwrap();
        let weight = a.weight() + b.weight();
        queue.push((weight, order, Node::Inner { weight, left: Box::new(a), right: Box::new(b) }));
        order += 1;
    }
    queue.pop().map(|(_, _, n)| n)
}

/// Canonical codes from lengths: (code, length) per byte.
fn canonical(lengths: &[u8; 256]) -> Vec<(u32, u8)> {
    let mut syms: Vec<(u8, u8)> = (0..256).filter(|&b| lengths[b] > 0).map(|b| (lengths[b], b as u8)).collect();
    syms.sort();
    let mut codes = vec![(0u32, 0u8); 256];
    let mut code = 0u32;
    let mut prev_len = 0u8;
    for (len, b) in syms {
        code <<= len - prev_len;
        codes[b as usize] = (code, len);
        code += 1;
        prev_len = len;
    }
    codes
}

struct BitWriter {
    bytes: Vec<u8>,
    acc: u64,
    nbits: u32,
}

impl BitWriter {
    fn new() -> Self {
        BitWriter { bytes: Vec::new(), acc: 0, nbits: 0 }
    }
    fn put(&mut self, code: u32, len: u8) {
        self.acc = (self.acc << len) | code as u64;
        self.nbits += len as u32;
        while self.nbits >= 8 {
            self.nbits -= 8;
            self.bytes.push((self.acc >> self.nbits) as u8);
        }
        self.acc &= (1 << self.nbits) - 1;
    }
    fn finish(mut self) -> Vec<u8> {
        if self.nbits > 0 {
            self.bytes.push((self.acc << (8 - self.nbits)) as u8);
        }
        self.bytes
    }
}

struct BitReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Iterator for BitReader<'a> {
    type Item = bool;
    fn next(&mut self) -> Option<bool> {
        let byte = *self.bytes.get(self.pos / 8)?;
        let bit = byte >> (7 - self.pos % 8) & 1 == 1;
        self.pos += 1;
        Some(bit)
    }
}

fn b64() -> &'static [u8] { "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".as_bytes() }

fn base64(data: &[u8]) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in chunks(data, 3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(b64()[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn unbase64(s: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let clean: Vec<u8> = s.bytes().filter(|b| !(*b as char).is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return Err(format!("length {} is not a multiple of 4", clean.len()));
    }
    for quad in chunks(&clean, 4) {
        let mut n = 0u32;
        let mut pad = 0;
        for &c in quad {
            let v = match c {
                b'=' => {
                    pad += 1;
                    0
                }
                _ => b64().iter().position(|&x| x == c).ok_or(format!("bad base64 byte {:?}", c as char))? as u32,
            };
            n = n << 6 | v;
        }
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&bytes[..3 - pad]);
    }
    Ok(out)
}

fn compress(data: &[u8]) -> Vec<u8> {
    let mut freq = [0u32; 256];
    for &b in data {
        freq[b as usize] += 1;
    }
    let mut lengths = [0u8; 256];
    if let Some(tree) = build_tree(&freq) {
        tree.lengths(0, &mut lengths);
    }
    let codes = canonical(&lengths);
    let mut out = Vec::new();
    let n = data.len() as u32;
    out.extend_from_slice(&[(n >> 24) as u8, (n >> 16) as u8, (n >> 8) as u8, n as u8]);
    out.extend_from_slice(&lengths);
    let mut w = BitWriter::new();
    for &b in data {
        let (code, len) = codes[b as usize];
        w.put(code, len);
    }
    out.extend(w.finish());
    out
}

fn decompress(packed: &[u8]) -> Result<Vec<u8>, String> {
    if packed.len() < 260 {
        return Err("truncated header".into());
    }
    let n = ((packed[0] as u32) << 24 | (packed[1] as u32) << 16 | (packed[2] as u32) << 8 | packed[3] as u32) as usize;
    let mut lengths = [0u8; 256];
    lengths.copy_from_slice(&packed[4..260]);
    let codes = canonical(&lengths);
    let mut table: Vec<((u32, u8), u8)> = (0..256).filter(|&b| lengths[b] > 0).map(|b| (codes[b], b as u8)).collect();
    table.sort();
    let mut out = Vec::with_capacity(n);
    let (mut code, mut len) = (0u32, 0u8);
    for bit in (BitReader { bytes: &packed[260..], pos: 0 }) {
        if out.len() == n {
            break;
        }
        code = code << 1 | bit as u32;
        len += 1;
        if let Some(i) = table.iter().position(|&(k, _)| k == (code, len)) {
            out.push(table[i].1);
            code = 0;
            len = 0;
        } else if len > 32 {
            return Err("bad code".into());
        }
    }
    if out.len() != n {
        return Err(format!("short data: {} of {}", out.len(), n));
    }
    Ok(out)
}

fn main() {
    let mut input = Vec::new();
    io::stdin().read_to_end(&mut input).unwrap();
    for (name, data) in [("stdin", input.as_slice()), ("empty", &b""[..]), ("one byte", b"zzzzzzzz"), ("binary", &[0u8, 255, 0, 128, 7, 7, 7, 255][..])] {
        let packed = compress(data);
        let body = packed.len() - 260;
        let armoured = base64(&packed);
        let back = unbase64(&armoured).and_then(|p| decompress(&p));
        let ok = back.as_ref().map(|v| v.as_slice()) == Ok(data);
        println!(
            "{:>8}: {} bytes -> {} bits of code ({} bytes), {:.1}% ; base64 {} chars ; round trip {}",
            name,
            data.len(),
            body * 8,
            body,
            if data.is_empty() { 0.0 } else { body as f64 * 100.0 / data.len() as f64 },
            armoured.len(),
            ok
        );
    }

    let mut freq = [0u32; 256];
    input.iter().for_each(|&b| freq[b as usize] += 1);
    let mut lengths = [0u8; 256];
    build_tree(&freq).unwrap().lengths(0, &mut lengths);
    let codes = canonical(&lengths);
    let mut top: Vec<(u32, u8)> = (0..256usize).map(|b| (freq[b], b as u8)).filter(|p| p.0 > 0).collect();
    top.sort_by(|a, b| b.cmp(a));
    for &(f, b) in top.iter().take(8) {
        let (code, len) = codes[b as usize];
        println!("{:>6?} x{:<4} {:0>width$b}", b as char, f, code, width = len as usize);
    }
    let bits: u64 = (0..256).map(|b| freq[b] as u64 * lengths[b] as u64).sum();
    let entropy_bits = bits as f64 / input.len() as f64;
    println!("{} symbols, {:.3} bits/byte", top.len(), entropy_bits);

    for s in ["", "f", "fo", "foo", "foob", "fooba", "foobar"] {
        let e = base64(s.as_bytes());
        println!("{:<8} {:<10} {:?}", format!("{:?}", s), e, unbase64(&e).map(|v| String::from_utf8(v).unwrap()));
    }
    println!("{:?}", unbase64("abc"));
    println!("{:?}", unbase64("ab!d"));
    println!("{:?}", decompress(&[1, 2, 3]));
    let mut corrupt = compress(b"hello hello hello");
    corrupt.truncate(corrupt.len() - 1);
    println!("{:?}", decompress(&corrupt));
}
fn chunks<T>(v: &[T], n: usize) -> Vec<&[T]> { let mut o = Vec::new(); let mut i = 0; while i < v.len() { let e = (i + n).min(v.len()); o.push(&v[i..e]); i = e; } o }
