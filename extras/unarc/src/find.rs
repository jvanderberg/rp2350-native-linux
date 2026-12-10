// SPDX-License-Identifier: MIT
//! Where the archive is in the file, and what kind.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};

use delharc::LhaHeader;
use unarj_rs::arj_archive::ArjArchieve;

/// A ZIP's central directory: where it is (as the archive says), its
/// size and entries, and the bytes in front of the archive (a DOS
/// self-extractor's), which every offset in it is off by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zip {
    pub prefix: u64,
    pub cd_offset: u64,
    pub cd_size: u64,
    pub entries: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Zip(Zip),
    /// ARJ, its main header this far into the file
    Arj(u64),
    /// LHA, its first header this far in
    Lha(u64),
}

pub fn le16(b: &[u8], at: usize) -> u64 {
    u64::from(u16::from_le_bytes([b[at], b[at + 1]]))
}

pub fn le32(b: &[u8], at: usize) -> u64 {
    u64::from(u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]))
}

/// The archive in `f`: the first ARJ or LHA header that checks out, or
/// a ZIP if its end has a central directory, whichever starts first. (A
/// ZIP stored last in an ARJ or LHA archive leaves its central directory
/// at the end of the file; the ARJ or LHA header comes before it.)
pub fn find(f: &mut File) -> io::Result<Option<Kind>> {
    let zip = find_zip(f)?;
    if let Some(k) = scan(f, zip.map(|z| z.prefix))? {
        return Ok(Some(k));
    }
    Ok(zip.map(Kind::Zip))
}

/// A ZIP's end of central directory record, in the last 64 KiB and 22
/// bytes (its comment can be up to 64 KiB).
fn find_zip(f: &mut File) -> io::Result<Option<Zip>> {
    let len = f.seek(SeekFrom::End(0))?;
    let tail_len = len.min(22 + 0xffff);
    let start = len - tail_len;
    let mut tail = vec![0u8; tail_len as usize];
    f.seek(SeekFrom::Start(start))?;
    f.read_exact(&mut tail)?;
    let Some(at) = (0..tail.len().saturating_sub(21)).rev().find(|&i| {
        tail[i..i + 4] == *b"PK\x05\x06" && i + 22 + le16(&tail, i + 20) as usize <= tail.len()
    }) else {
        return Ok(None);
    };
    let e = &tail[at..];
    let (entries, cd_size, cd_offset) = (le16(e, 10), le32(e, 12), le32(e, 16));
    if entries == 0xffff || cd_size == 0xffff_ffff || cd_offset == 0xffff_ffff {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "a ZIP64 archive",
        ));
    }
    let end = start + at as u64;
    let Some(prefix) = end
        .checked_sub(cd_size)
        .and_then(|cd| cd.checked_sub(cd_offset))
    else {
        return Ok(None);
    };
    if entries > 0 {
        let mut sig = [0u8; 4];
        f.seek(SeekFrom::Start(prefix + cd_offset))?;
        f.read_exact(&mut sig)?;
        if sig != *b"PK\x01\x02" {
            return Ok(None); // "PK\5\6" by chance, in something else
        }
    }
    Ok(Some(Zip {
        prefix,
        cd_offset,
        cd_size,
        entries,
    }))
}

/// The first ARJ main header or LHA header in `f` (before `end`, if
/// given) with its checksum right and that its decoder reads: a
/// signature alone turns up by chance in a DOS program.
fn scan(f: &mut File, end: Option<u64>) -> io::Result<Option<Kind>> {
    const BLOCK: usize = 64 * 1024;
    const OVERLAP: usize = 8;
    let mut buf = vec![0u8; BLOCK + OVERLAP];
    let mut base = 0u64; // the file offset of buf[0]
    let mut have = 0usize;
    loop {
        // (checking a header moves the file's position)
        f.seek(SeekFrom::Start(base + have as u64))?;
        let n = f.read(&mut buf[have..])?;
        let eof = n == 0;
        have += n;
        // candidates whose signature is all in the buffer
        let last = if eof {
            have
        } else {
            have.saturating_sub(OVERLAP)
        };
        for i in 0..last {
            let at = base + i as u64;
            if end.is_some_and(|e| at >= e) {
                return Ok(None);
            }
            let b = &buf[..have];
            if b[i] == 0x60 && b.get(i + 1) == Some(&0xea) && arj_header(f, at)? {
                return Ok(Some(Kind::Arj(at)));
            }
            if at >= 2 && b[i] == b'-' && b.get(i + 4) == Some(&b'-') && lha_header(f, at - 2)? {
                return Ok(Some(Kind::Lha(at - 2)));
            }
        }
        if eof {
            return Ok(None);
        }
        // keep the tail, whose signatures may go on in the next block
        buf.copy_within(last..have, 0);
        base += last as u64;
        have -= last;
    }
}

/// Read up to `n` bytes at `at` (fewer at the end of the file).
fn read_at(f: &mut File, at: u64, n: usize) -> io::Result<Vec<u8>> {
    let mut b = Vec::with_capacity(n);
    f.seek(SeekFrom::Start(at))?;
    f.take(n as u64).read_to_end(&mut b)?;
    Ok(b)
}

/// An ARJ main header at `at`: 60 EA, its size (up to 2600), the header,
/// its CRC-32; the file type of a main header (2); and unarj-rs reads it
/// and the first file's header.
fn arj_header(f: &mut File, at: u64) -> io::Result<bool> {
    let b = read_at(f, at, 4 + 2600 + 4)?;
    if b.len() < 4 {
        return Ok(false);
    }
    let size = le16(&b, 2) as usize;
    if !(30..=2600).contains(&size) || b.len() < 4 + size + 4 {
        return Ok(false);
    }
    let h = &b[4..4 + size];
    if h[6] != 2 || u64::from(crc32fast::hash(h)) != le32(&b, 4 + size) {
        return Ok(false);
    }
    let opens = ArjArchieve::new(At::new(&mut *f, at)?).and_then(|mut a| a.get_next_entry());
    Ok(opens.is_ok())
}

/// An LHA header at `at`, by its method ("-lh5-" and the like), for
/// levels 0 and 1 its checksum, and delharc reading it (which checks a
/// level 2 header's CRC-16).
fn lha_header(f: &mut File, at: u64) -> io::Result<bool> {
    let b = read_at(f, at, 2 + 255)?;
    if b.len() < 24 {
        return Ok(false);
    }
    let method = &b[2..7];
    let known = method[0] == b'-'
        && method[4] == b'-'
        && matches!(&method[1..3], b"lh" | b"lz" | b"pm")
        && method[3].is_ascii_alphanumeric();
    if !known {
        return Ok(false);
    }
    let plausible = match b[20] {
        0 | 1 => {
            let size = b[0] as usize;
            size >= 22
                && b.len() >= 2 + size
                && b[2..2 + size].iter().fold(0u8, |s, &x| s.wrapping_add(x)) == b[1]
        }
        2 => le16(&b, 0) >= 26,
        _ => false,
    };
    if !plausible {
        return Ok(false);
    }
    let mut r = io::BufReader::new(At::new(&mut *f, at)?);
    Ok(matches!(LhaHeader::read(&mut r), Ok(Some(_))))
}

/// A reader of the file from `base` on, as if the archive started it.
pub struct At<R> {
    inner: R,
    base: u64,
}

impl<R: Seek> At<R> {
    pub fn new(mut inner: R, base: u64) -> io::Result<Self> {
        inner.seek(SeekFrom::Start(base))?;
        Ok(At { inner, base })
    }
}

impl<R: Read> Read for At<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }
}

impl<R: Seek> Seek for At<R> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let p = match pos {
            SeekFrom::Start(n) => self.inner.seek(SeekFrom::Start(self.base + n))?,
            other => self.inner.seek(other)?,
        };
        p.checked_sub(self.base)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "seek before the archive"))
    }
}
