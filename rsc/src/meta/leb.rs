//! LEB128 varints: unsigned, and signed by zigzag. The writer appends to a
//! `Vec<u8>`; the reader checks every length and range. Out of line: they
//! are called from hundreds of places, and the board's text is scarce.

use alloc::vec::Vec;

use super::{Error, R};

/// Append `v`, 7 bits a byte, low first.
#[inline(never)]
pub fn u(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

/// Append `v` zigzagged (small magnitudes of either sign are short).
pub fn i(out: &mut Vec<u8>, v: i64) {
    u(out, ((v << 1) ^ (v >> 63)) as u64);
}

/// Append a length and the bytes.
pub fn bytes(out: &mut Vec<u8>, b: &[u8]) {
    u(out, b.len() as u64);
    out.extend_from_slice(b);
}

#[cold]
#[inline(never)]
pub fn bad(e: Error) -> Error {
    e
}

/// A reader over one blob.
pub struct Rd<'a> {
    b: &'a [u8],
    pub pos: usize,
}

impl<'a> Rd<'a> {
    pub fn new(b: &'a [u8]) -> Rd<'a> {
        Rd { b, pos: 0 }
    }

    pub fn at_end(&self) -> bool {
        self.pos == self.b.len()
    }

    #[inline(never)]
    pub fn byte(&mut self) -> R<u8> {
        let x = *self.b.get(self.pos).ok_or_else(|| bad(Error::Truncated))?;
        self.pos += 1;
        Ok(x)
    }

    #[inline(never)]
    pub fn u(&mut self) -> R<u64> {
        let mut v = 0u64;
        let mut sh = 0;
        loop {
            let x = self.byte()?;
            if sh == 63 && x > 1 {
                return Err(bad(Error::Truncated));
            }
            v |= ((x & 0x7f) as u64) << sh;
            if x < 0x80 {
                return Ok(v);
            }
            sh += 7;
        }
    }

    /// A u32: one byte without a loop, else up to five (the fifth's high
    /// bits clear), in 32-bit arithmetic. Most of what a reader decodes
    /// is these, and most of them one byte (std.rmeta's import was a
    /// fifth LEB128).
    #[inline(never)]
    pub fn u32(&mut self) -> R<u32> {
        let b = self.b;
        let mut p = self.pos;
        let x = *b.get(p).ok_or_else(|| bad(Error::Truncated))?;
        p += 1;
        if x < 0x80 {
            self.pos = p;
            return Ok(x as u32);
        }
        let mut v = (x & 0x7f) as u32;
        let mut sh = 7;
        loop {
            let x = *b.get(p).ok_or_else(|| bad(Error::Truncated))?;
            p += 1;
            if sh == 28 && x > 0x0f {
                return Err(bad(Error::OutOfRange));
            }
            v |= ((x & 0x7f) as u32) << sh;
            if x < 0x80 {
                self.pos = p;
                return Ok(v);
            }
            sh += 7;
        }
    }

    #[inline(never)]
    pub fn i(&mut self) -> R<i64> {
        let v = self.u()?;
        Ok((v >> 1) as i64 ^ -((v & 1) as i64))
    }

    #[inline(never)]
    pub fn bytes(&mut self) -> R<&'a [u8]> {
        let n = self.u32()? as usize;
        let end = self.pos.checked_add(n).filter(|&e| e <= self.b.len()).ok_or_else(|| bad(Error::Truncated))?;
        let s = &self.b[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    /// A count of things each at least one byte long: no more than the
    /// bytes left (a corrupt count can't make the reader allocate much).
    #[inline(never)]
    pub fn count(&mut self) -> R<usize> {
        let n = self.u32()? as usize;
        if n > self.b.len() - self.pos {
            return Err(bad(Error::Truncated));
        }
        Ok(n)
    }
}

/// Where a [`Win`] reads its section from.
pub trait Fill {
    /// `len` bytes at `off` in the section.
    fn fill(&self, off: u32, len: u32) -> R<Vec<u8>>;
}

/// A reader over a section read a window at a time (F3a: std's sema
/// section is never held whole), or over one blob it owns. `Rd`'s reads,
/// plus where it is and skipping.
pub struct Win<'f> {
    buf: Vec<u8>,
    pos: usize,
    /// the section offset of `buf[0]`, and the section's length
    base: u32,
    end: u32,
    src: Option<&'f dyn Fill>,
}

const WIN: usize = 4096;

impl<'f> Win<'f> {
    pub fn of(buf: Vec<u8>) -> Win<'static> {
        let end = buf.len() as u32;
        Win { buf, pos: 0, base: 0, end, src: None }
    }

    pub fn over(src: &'f dyn Fill, end: u32) -> Win<'f> {
        Win { buf: Vec::new(), pos: 0, base: 0, end, src: Some(src) }
    }

    /// The section offset read next.
    pub fn at(&self) -> u32 {
        self.base + self.pos as u32
    }

    /// `n` bytes ahead in the window, or the rest of the section.
    #[inline(never)]
    fn need(&mut self, n: usize) -> R<()> {
        // (not when the window holds the rest of the section)
        let short = self.pos + n > self.buf.len() && self.base as usize + self.buf.len() < self.end as usize;
        if let (Some(s), true) = (self.src, short) {
            let at = self.at().min(self.end);
            self.buf = s.fill(at, (n.max(WIN) as u32).min(self.end - at))?;
            (self.base, self.pos) = (at, 0);
        }
        Ok(())
    }

    fn rd<T>(&mut self, n: usize, f: fn(&mut Rd) -> R<T>) -> R<T> {
        self.need(n)?;
        let mut r = Rd::new(&self.buf[self.pos..]);
        let v = f(&mut r);
        self.pos += r.pos;
        v
    }

    pub fn u32(&mut self) -> R<u32> {
        self.rd(5, |r| r.u32())
    }

    pub fn u(&mut self) -> R<u64> {
        self.rd(10, |r| r.u())
    }

    /// A count of what follows: no more than the bytes left.
    pub fn count(&mut self) -> R<usize> {
        let n = self.u32()?;
        if n > self.end.saturating_sub(self.at()) {
            return Err(bad(Error::Truncated));
        }
        Ok(n as usize)
    }

    pub fn bytes(&mut self) -> R<&[u8]> {
        let n = self.u32()? as usize;
        self.need(n)?;
        let s = self.buf.get(self.pos..self.pos + n).ok_or_else(|| bad(Error::Truncated))?;
        self.pos += n;
        Ok(s)
    }

    /// Past `n` bytes.
    pub fn skip(&mut self, n: usize) {
        self.pos += n;
        if self.pos > self.buf.len() {
            // beyond the window: the next read fills from there
            self.base += self.pos as u32;
            (self.pos, self.buf) = (0, Vec::new());
        }
    }
}
