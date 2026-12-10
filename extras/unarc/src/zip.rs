// SPDX-License-Identifier: MIT
//! ZIP: stored and Deflate entries, the Deflate streamed to the file a
//! piece at a time, so a big file never has to fit in memory.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};

use miniz_oxide::inflate::stream::{inflate, InflateState};
use miniz_oxide::{DataFormat, MZError, MZFlush, MZStatus};

use crate::find::{le16, le32, Zip};
use crate::{save, Job};

/// An entry, from the central directory.
struct Entry {
    name: String,
    method: u64,
    flags: u64,
    crc: u32,
    size: u64,
    csize: u64,
    local: u64,
}

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_string())
}

fn entries(f: &mut File, z: Zip) -> io::Result<Vec<Entry>> {
    let mut cd = vec![0u8; z.cd_size as usize];
    f.seek(SeekFrom::Start(z.prefix + z.cd_offset))?;
    f.read_exact(&mut cd)?;
    let mut out = Vec::with_capacity(z.entries as usize);
    let mut p = 0usize;
    for _ in 0..z.entries {
        let e = cd
            .get(p..p + 46)
            .ok_or_else(|| bad("the central directory is cut short"))?;
        if e[..4] != *b"PK\x01\x02" {
            return Err(bad("a broken central directory"));
        }
        let (n, x, c) = (
            le16(e, 28) as usize,
            le16(e, 30) as usize,
            le16(e, 32) as usize,
        );
        let name = cd
            .get(p + 46..p + 46 + n)
            .ok_or_else(|| bad("the central directory is cut short"))?;
        out.push(Entry {
            name: String::from_utf8_lossy(name).into_owned(),
            method: le16(e, 10),
            flags: le16(e, 8),
            crc: le32(e, 16) as u32,
            csize: le32(e, 20),
            size: le32(e, 24),
            local: le32(e, 42),
        });
        p += 46 + n + x + c;
    }
    Ok(out)
}

pub fn extract(mut f: File, z: Zip, job: &mut Job) -> io::Result<()> {
    for e in entries(&mut f, z)? {
        if !job.wants(&e.name) {
            continue;
        }
        if job.list {
            job.listed(&e.name, e.size);
            continue;
        }
        if e.name.ends_with('/') || e.name.ends_with('\\') {
            job.directory(&e.name)?;
            continue;
        }
        if e.flags & 1 != 0 {
            return Err(bad(&format!("{}: encrypted", e.name)));
        }
        // the data is after the local header, whose name and extra field
        // can differ in length from the central directory's
        let mut h = [0u8; 30];
        f.seek(SeekFrom::Start(z.prefix + e.local))?;
        f.read_exact(&mut h)?;
        if h[..4] != *b"PK\x03\x04" {
            return Err(bad(&format!("{}: no local header", e.name)));
        }
        f.seek(SeekFrom::Current((le16(&h, 26) + le16(&h, 28)) as i64))?;
        if e.method != 0 && e.method != 8 {
            let m = e.method;
            return Err(bad(&format!(
                "{}: compression method {m}, not stored or Deflate",
                e.name
            )));
        }
        let path = job.place(&e.name)?;
        let mut data = BufReader::new((&mut f).take(e.csize));
        save(&path, |w| {
            let mut out = Checked::new(w);
            if e.method == 0 {
                io::copy(&mut data, &mut out)?;
            } else {
                inflate_to(&mut data, &mut out)?;
            }
            if out.len != e.size || out.crc.clone().finalize() != e.crc {
                return Err(bad(&format!("{}: CRC or size wrong", e.name)));
            }
            Ok(out.len)
        })?;
        job.extracted(&path, e.size);
    }
    Ok(())
}

/// Raw Deflate from `r` to `w`, to the end of the stream.
fn inflate_to(r: &mut impl Read, w: &mut impl Write) -> io::Result<()> {
    let mut st = InflateState::new_boxed(DataFormat::Raw);
    let mut inb = vec![0u8; 16 * 1024];
    let mut outb = vec![0u8; 32 * 1024];
    let (mut pos, mut have, mut eof) = (0usize, 0usize, false);
    loop {
        if pos == have && !eof {
            have = r.read(&mut inb)?;
            pos = 0;
            eof = have == 0;
        }
        let res = inflate(&mut st, &inb[pos..have], &mut outb, MZFlush::None);
        pos += res.bytes_consumed;
        w.write_all(&outb[..res.bytes_written])?;
        match res.status {
            Ok(MZStatus::StreamEnd) => return Ok(()),
            Ok(_) => {}
            // no progress without more input
            Err(MZError::Buf) if !eof => {}
            Err(MZError::Buf) => return Err(bad("the compressed data is cut short")),
            Err(e) => return Err(bad(&format!("broken compressed data ({e:?})"))),
        }
        if eof && pos == have && res.bytes_written == 0 {
            return Err(bad("the compressed data is cut short"));
        }
    }
}

/// A writer that counts and checksums what goes through it.
struct Checked<W> {
    inner: W,
    crc: crc32fast::Hasher,
    len: u64,
}

impl<W> Checked<W> {
    fn new(inner: W) -> Self {
        Checked {
            inner,
            crc: crc32fast::Hasher::new(),
            len: 0,
        }
    }
}

impl<W: Write> Write for Checked<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.crc.update(&buf[..n]);
        self.len += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
