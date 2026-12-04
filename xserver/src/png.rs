// SPDX-License-Identifier: MIT
//! Just enough PNG to save a window: RGB, deflate's stored blocks (no
//! compression), for checking what the server drew. Written a row at a
//! time, so that saving a big window costs no more than one copy of it
//! (the board's process has 4 MiB in all).

use std::io::{self, Write};

fn crc32(data: &[u8], mut c: u32) -> u32 {
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb88320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    c
}

fn chunk(out: &mut impl Write, kind: &[u8; 4], data: &[u8]) -> io::Result<()> {
    out.write_all(&(data.len() as u32).to_be_bytes())?;
    out.write_all(kind)?;
    out.write_all(data)?;
    out.write_all(&(!crc32(data, crc32(kind, !0))).to_be_bytes())
}

/// The IDAT chunk's body, written as it is made, with its CRC kept.
struct Idat<'a, W: Write> {
    out: &'a mut W,
    crc: u32,
}

impl<W: Write> Idat<'_, W> {
    fn put(&mut self, b: &[u8]) -> io::Result<()> {
        self.crc = crc32(b, self.crc);
        self.out.write_all(b)
    }
}

/// A w x h image as a PNG file: row(y, buf) puts row y in buf as 0xRRGGBB.
pub fn write(
    out: &mut impl Write,
    w: u32,
    h: u32,
    mut row_of: impl FnMut(u32, &mut [u32]),
) -> io::Result<()> {
    let row = 1 + 3 * w as usize; // a filter byte, then RGB
    let raw_len = row * h as usize;
    let blocks = raw_len.div_ceil(65535).max(1);
    // zlib header, the stored blocks with their 5-byte headers, Adler-32
    let idat_len = 2 + raw_len + 5 * blocks + 4;
    out.write_all(b"\x89PNG\r\n\x1a\n")?;
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(out, b"IHDR", &ihdr)?;
    out.write_all(&(idat_len as u32).to_be_bytes())?;
    out.write_all(b"IDAT")?;
    let mut z = Idat {
        out,
        crc: crc32(b"IDAT", !0),
    };
    z.put(&[0x78, 0x01])?;
    let (mut a, mut b) = (1u32, 0u32);
    let (mut left, mut in_block) = (raw_len, 0usize);
    let mut line = Vec::with_capacity(row);
    let mut px = vec![0u32; w as usize];
    for y in 0..h {
        row_of(y, &mut px);
        line.clear();
        line.push(0);
        for &p in &px {
            line.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
        for &x in &line {
            a = (a + x as u32) % 65521;
            b = (b + a) % 65521;
        }
        // the row, across block boundaries
        let mut rest = &line[..];
        while !rest.is_empty() {
            if in_block == 0 {
                let n = left.min(65535);
                let last = left == n;
                z.put(&[last as u8])?;
                z.put(&(n as u16).to_le_bytes())?;
                z.put(&(!(n as u16)).to_le_bytes())?;
                in_block = n;
            }
            let k = rest.len().min(in_block);
            z.put(&rest[..k])?;
            rest = &rest[k..];
            in_block -= k;
            left -= k;
        }
    }
    z.put(&(b << 16 | a).to_be_bytes())?;
    let crc = !z.crc;
    out.write_all(&crc.to_be_bytes())?;
    chunk(out, b"IEND", &[])
}
