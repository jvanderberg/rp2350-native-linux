// SPDX-License-Identifier: MIT
//! Images, kept small. A picture is decoded a row at a time where the
//! format allows it (PNG; JPEG is scaled down while it is decoded, by 1/2,
//! 1/4 or 1/8), shrunk to its size on the page by averaging, put over the
//! page's background where it is transparent, and reduced with
//! Floyd-Steinberg dithering: to 16 bits a pixel (RGB565), or on a palette
//! screen straight to its entries, a byte a pixel (one dithering, not two).
//! So the memory an image holds is what is shown, not four bytes a pixel of
//! what was sent; a JPEG's picture is reduced in the decoder's own buffer,
//! and the file is let go as soon as it is decoded.
//!
//! Limits, all set from the command line:
//! - a download limit (`Request::max_bytes`, in main.rs);
//! - the largest size shown (`max_w` x `max_h`): bigger ones are scaled;
//! - a decode budget: the most memory a decoder may use for its buffers,
//!   estimated from the image's header before decoding starts. Images over
//!   it (progressive JPEGs, interlaced PNGs and GIFs, which need the whole
//!   picture in memory at full size) are not shown.

use crate::layout::fit;
use std::io::Cursor;

/// A picture reduced for the screen: w x h pixels, rows of w, as RGB565
/// (two bytes a pixel, little-endian) or as palette entries (a byte each).
pub struct Img {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
    pub indexed: bool,
}

/// A palette screen's colours, for pictures reduced straight to its entries.
pub struct Palette {
    ent: Vec<[i32; 3]>,
    /// the nearest entry of each RGB565 colour, for a palette too big to
    /// search at every pixel (empty for a small one)
    lut: Vec<u8>,
}

/// Palettes up to this many entries are searched at every pixel.
const SEARCH_MAX: usize = 16;

impl Palette {
    /// From the entries as 0xRRGGBB.
    pub fn new(pal: &[u32]) -> Palette {
        let ent: Vec<[i32; 3]> = pal
            .iter()
            .map(|&c| {
                [
                    (c >> 16 & 255) as i32,
                    (c >> 8 & 255) as i32,
                    (c & 255) as i32,
                ]
            })
            .collect();
        let mut p = Palette {
            ent,
            lut: Vec::new(),
        };
        if p.ent.len() > SEARCH_MAX {
            p.lut = (0..65536u32)
                .map(|k| {
                    p.search([
                        ((k >> 11 & 31) * 255 / 31) as i32,
                        ((k >> 5 & 63) * 255 / 63) as i32,
                        ((k & 31) * 255 / 31) as i32,
                    ]) as u8
                })
                .collect();
        }
        p
    }

    /// The entry that looks nearest c: the channels weighted as the eye
    /// sees their differences.
    fn search(&self, c: [i32; 3]) -> usize {
        let mut best = (0, i32::MAX);
        for (i, e) in self.ent.iter().enumerate() {
            let (r, g, b) = (e[0] - c[0], e[1] - c[1], e[2] - c[2]);
            let d = 2 * r * r + 4 * g * g + 3 * b * b;
            if d < best.1 {
                best = (i, d);
            }
        }
        best.0
    }

    fn nearest(&self, c: [i32; 3]) -> usize {
        if self.lut.is_empty() {
            self.search(c)
        } else {
            let k = (c[0] as usize >> 3) << 11 | (c[1] as usize >> 2) << 5 | c[2] as usize >> 3;
            self.lut[k] as usize
        }
    }
}

pub struct Limits<'a> {
    pub max_w: i32,
    pub max_h: i32,
    /// bytes
    pub budget: usize,
    /// a palette screen's colours: reduce to its entries, not RGB565
    pub pal: Option<&'a Palette>,
}

impl Limits<'_> {
    fn bpp(&self) -> usize {
        if self.pal.is_some() {
            1
        } else {
            2
        }
    }
}

/// The size to show an image at: the size its tag asked for, or else its
/// own, fitted into the limits and never larger than the picture itself.
pub fn target_size(
    sw: i32,
    sh: i32,
    want: Option<(i32, i32)>,
    max_w: i32,
    max_h: i32,
) -> (i32, i32) {
    let (w, h) = want.unwrap_or((sw, sh));
    let (mut tw, mut th) = fit(w, h, max_w, max_h);
    if tw > sw || th > sh {
        (tw, th) = fit(tw, th, sw, sh);
    }
    (tw.max(1), th.max(1))
}

/// Area-averaging downscaler with dithering, fed source rows from the top.
/// Target row ty goes to out[ty * tw * bpp..]: before source row sy is
/// read, every target row it comes after has been written ([`catch_up`]),
/// so out can be the source's own buffer when a target row takes no more
/// bytes than a source row (each row written lies wholly before the source
/// rows still to read).
///
/// [`catch_up`]: Scaler::catch_up
struct Scaler<'a> {
    sw: usize,
    sh: usize,
    tw: usize,
    th: usize,
    /// sums of r, g, b for the current target row
    acc: Vec<u32>,
    /// source columns per target column
    cols: Vec<u32>,
    rows_in: u32,
    ty: usize,
    bg: [u8; 3],
    err: Vec<i32>,
    err_next: Vec<i32>,
    pal: Option<&'a Palette>,
}

impl<'a> Scaler<'a> {
    fn new(
        sw: usize,
        sh: usize,
        tw: usize,
        th: usize,
        bg: [u8; 3],
        pal: Option<&'a Palette>,
    ) -> Self {
        let tw = tw.clamp(1, sw.max(1));
        let th = th.clamp(1, sh.max(1));
        let mut cols = vec![0u32; tw];
        for x in 0..sw {
            cols[x * tw / sw] += 1;
        }
        Scaler {
            sw,
            sh,
            tw,
            th,
            acc: vec![0; tw * 3],
            cols,
            rows_in: 0,
            ty: 0,
            bg,
            err: vec![0; (tw + 2) * 3],
            err_next: vec![0; (tw + 2) * 3],
            pal,
        }
    }

    fn bpp(&self) -> usize {
        if self.pal.is_some() {
            1
        } else {
            2
        }
    }

    /// The bytes of the reduced picture.
    fn out_len(&self) -> usize {
        self.tw * self.th * self.bpp()
    }

    /// Write the target rows that come before source row sy.
    fn catch_up(&mut self, sy: usize, out: &mut [u8]) {
        let ty = (sy * self.th / self.sh).min(self.th);
        while ty > self.ty {
            self.emit(out);
        }
    }

    /// Source row sy, as RGBA (alpha 255 for opaque formats); catch_up(sy)
    /// first.
    fn add(&mut self, sy: usize, px: impl Fn(usize) -> [u8; 4]) {
        if sy >= self.sh {
            return;
        }
        let (sw, tw) = (self.sw, self.tw);
        let bg = self.bg;
        let mut tx = 0;
        let mut next_edge = sw.div_ceil(tw); // first x of target column 1
        for x in 0..sw {
            // tx = x * tw / sw, kept incrementally
            while x >= next_edge && tx + 1 < tw {
                tx += 1;
                next_edge = ((tx + 1) * sw).div_ceil(tw);
            }
            let [r, g, b, a] = px(x);
            let (r, g, b) = if a == 255 {
                (r as u32, g as u32, b as u32)
            } else {
                let a = a as u32;
                let mix = |c: u8, k: u8| (c as u32 * a + k as u32 * (255 - a)) / 255;
                (mix(r, bg[0]), mix(g, bg[1]), mix(b, bg[2]))
            };
            let o = tx * 3;
            self.acc[o] += r;
            self.acc[o + 1] += g;
            self.acc[o + 2] += b;
        }
        self.rows_in += 1;
    }

    /// Source row sy into a separate out.
    fn row(&mut self, sy: usize, out: &mut [u8], px: impl Fn(usize) -> [u8; 4]) {
        self.catch_up(sy, out);
        self.add(sy, px);
    }

    /// Finish target row ty: average, dither, store.
    fn emit(&mut self, out: &mut [u8]) {
        if self.ty >= self.th {
            return;
        }
        let rows = self.rows_in.max(1);
        std::mem::swap(&mut self.err, &mut self.err_next);
        self.err_next.iter_mut().for_each(|e| *e = 0);
        let bpp = self.bpp();
        let base = self.ty * self.tw * bpp;
        for x in 0..self.tw {
            let n = self.cols[x].max(1) * rows;
            let mut c = [0i32; 3];
            for (i, v) in c.iter_mut().enumerate() {
                let avg = if self.rows_in == 0 {
                    self.bg[i] as i32 // a target row no source row reached
                } else {
                    (self.acc[x * 3 + i] / n) as i32
                };
                *v = (avg + self.err[(x + 1) * 3 + i] / 16).clamp(0, 255);
            }
            // the colour shown, and what it misses by
            let back = match self.pal {
                Some(p) => {
                    let e = p.nearest(c);
                    out[base + x] = e as u8;
                    p.ent[e]
                }
                None => {
                    let q = |v: i32, levels: i32| (v * levels + 127) / 255;
                    let (r, g, b) = (q(c[0], 31), q(c[1], 63), q(c[2], 31));
                    let px = (r << 11 | g << 5 | b) as u16;
                    out[base + x * 2..base + x * 2 + 2].copy_from_slice(&px.to_le_bytes());
                    [r * 255 / 31, g * 255 / 63, b * 255 / 31]
                }
            };
            for i in 0..3 {
                // Floyd-Steinberg: 7 right, 3 down-left, 5 down, 1 down-right (sixteenths)
                let err = c[i] - back[i];
                let e = (x + 1) * 3 + i;
                self.err[e + 3] += err * 7;
                self.err_next[e - 3] += err * 3;
                self.err_next[e] += err * 5;
                self.err_next[e + 3] += err;
            }
        }
        self.acc.iter_mut().for_each(|a| *a = 0);
        self.rows_in = 0;
        self.ty += 1;
    }

    /// The rest of the target rows; out's first out_len() bytes are the
    /// picture.
    fn finish(mut self, mut out: Vec<u8>) -> Img {
        while self.ty < self.th {
            self.emit(&mut out);
        }
        out.truncate(self.out_len());
        out.shrink_to_fit();
        Img {
            w: self.tw as i32,
            h: self.th as i32,
            px: out,
            indexed: self.pal.is_some(),
        }
    }
}

/// Decode an image file into a picture of at most max_w x max_h. The file
/// is let go as soon as it is no longer needed.
pub fn decode(
    data: Vec<u8>,
    want: Option<(i32, i32)>,
    lim: &Limits,
    bg: [u8; 3],
) -> Result<Img, String> {
    if data.starts_with(b"\x89PNG") {
        png(&data, want, lim, bg)
    } else if data.starts_with(&[0xFF, 0xD8]) {
        jpeg(data, want, lim, bg)
    } else if data.starts_with(b"GIF8") {
        gif(&data, want, lim, bg)
    } else if data.len() > 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Err("WebP".into())
    } else if data.starts_with(b"<svg") || data.starts_with(b"<?xml") {
        Err("SVG".into())
    } else {
        Err("unknown format".into())
    }
}

fn too_big(need: usize, lim: &Limits) -> String {
    format!(
        "{} KB to decode, over -imgmem {}",
        need.div_ceil(1024),
        lim.budget / 1024
    )
}

/// The buffer for a picture of tw x th, fallibly: a page's image that
/// finds no memory is not shown, the browser goes on.
fn out_buf(tw: i32, th: i32, lim: &Limits) -> Result<Vec<u8>, String> {
    let n = tw.max(1) as usize * th.max(1) as usize * lim.bpp();
    let mut v = Vec::new();
    v.try_reserve_exact(n)
        .map_err(|_| "no memory".to_string())?;
    v.resize(n, 0);
    Ok(v)
}

fn png(data: &[u8], want: Option<(i32, i32)>, lim: &Limits, bg: [u8; 3]) -> Result<Img, String> {
    let mut dec =
        png::Decoder::new_with_limits(Cursor::new(data), png::Limits { bytes: lim.budget });
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().map_err(|e| format!("PNG: {e}"))?;
    let (sw, sh, interlaced) = {
        let i = r.info();
        (i.width as usize, i.height as usize, i.interlaced)
    };
    let (ct, _) = r.output_color_type();
    let ch = ct.samples();
    let (tw, th) = target_size(sw as i32, sh as i32, want, lim.max_w, lim.max_h);
    let out_bytes = tw as usize * th as usize * lim.bpp();
    let get = move |row: &[u8], x: usize| -> [u8; 4] {
        let p = &row[x * ch..x * ch + ch];
        match ch {
            1 => [p[0], p[0], p[0], 255],
            2 => [p[0], p[0], p[0], p[1]],
            3 => [p[0], p[1], p[2], 255],
            _ => [p[0], p[1], p[2], p[3]],
        }
    };
    if interlaced {
        // the passes cover the picture out of order: decode it whole
        let need = r.output_buffer_size().ok_or("PNG too large")?;
        let total = need
            .checked_add(out_bytes)
            .ok_or_else(|| too_big(usize::MAX, lim))?;
        if total > lim.budget {
            return Err(too_big(need, lim));
        }
        let mut s = Scaler::new(sw, sh, tw as usize, th as usize, bg, lim.pal);
        let mut buf = vec![0u8; need];
        let info = r.next_frame(&mut buf).map_err(|e| format!("PNG: {e}"))?;
        let ls = info.line_size;
        let mut out = out_buf(tw, th, lim)?;
        for y in 0..sh {
            let row = &buf[y * ls..(y + 1) * ls];
            s.row(y, &mut out, |x| get(row, x));
        }
        drop(buf);
        Ok(s.finish(out))
    } else {
        let row_need = sw
            .checked_mul(ch)
            .and_then(|v| v.checked_mul(3))
            .ok_or_else(|| too_big(usize::MAX, lim))?;
        let total = row_need
            .checked_add(out_bytes)
            .ok_or_else(|| too_big(usize::MAX, lim))?;
        if total > lim.budget {
            return Err(too_big(row_need, lim));
        }
        let mut s = Scaler::new(sw, sh, tw as usize, th as usize, bg, lim.pal);
        let mut out = out_buf(tw, th, lim)?;
        let mut y = 0;
        while let Some(row) = r.next_row().map_err(|e| format!("PNG: {e}"))? {
            let d = row.data();
            s.row(y, &mut out, |x| get(d, x));
            y += 1;
        }
        drop(r);
        Ok(s.finish(out))
    }
}

fn jpeg(data: Vec<u8>, want: Option<(i32, i32)>, lim: &Limits, bg: [u8; 3]) -> Result<Img, String> {
    use jpeg_decoder::{CodingProcess, PixelFormat};
    let mut d = jpeg_decoder::Decoder::new(Cursor::new(&data[..]));
    d.read_info().map_err(|e| format!("JPEG: {e}"))?;
    let info = d.info().ok_or("JPEG: no header")?;
    let (sw, sh) = (info.width as i32, info.height as i32);
    let comps = info.pixel_format.pixel_bytes();
    let (tw, th) = target_size(sw, sh, want, lim.max_w, lim.max_h);
    // decode at the smallest of 1/8, 1/4, 1/2, 1 that is at least the target
    let (ow, oh) = d
        .scale(tw as u16, th as u16)
        .map_err(|e| format!("JPEG: {e}"))?;
    let (ow, oh) = (ow as usize, oh as usize);
    // the decoder's buffers: the scaled planes and the output (the picture
    // is reduced into the output); a progressive image also keeps every
    // coefficient at full size
    let mut need = ow
        .checked_mul(oh)
        .and_then(|v| v.checked_mul(comps))
        .and_then(|v| v.checked_mul(2))
        .ok_or_else(|| too_big(usize::MAX, lim))?;
    if info.coding_process != CodingProcess::DctSequential {
        let full = (sw as usize)
            .checked_mul(sh as usize)
            .and_then(|v| v.checked_mul(comps))
            .and_then(|v| v.checked_mul(2))
            .ok_or_else(|| too_big(usize::MAX, lim))?;
        need = need
            .checked_add(full)
            .ok_or_else(|| too_big(usize::MAX, lim))?;
    }
    if need > lim.budget {
        return Err(too_big(need, lim));
    }
    d.set_max_decoding_buffer_size(lim.budget);
    let mut px = d.decode().map_err(|e| format!("JPEG: {e}"))?;
    drop(d);
    drop(data);
    let mut s = Scaler::new(ow, oh, tw as usize, th as usize, bg, lim.pal);
    let fmt = info.pixel_format;
    let rl = ow * comps;
    let get = move |row: &[u8], x: usize| match fmt {
        PixelFormat::L8 => [row[x], row[x], row[x], 255],
        PixelFormat::L16 => [row[x * 2], row[x * 2], row[x * 2], 255],
        PixelFormat::RGB24 => [row[x * 3], row[x * 3 + 1], row[x * 3 + 2], 255],
        PixelFormat::CMYK32 => {
            // the decoder gives inverted CMYK for Adobe files
            let p = &row[x * 4..x * 4 + 4];
            let k = p[3] as u32;
            let c = |v: u8| (v as u32 * k / 255) as u8;
            [c(p[0]), c(p[1]), c(p[2]), 255]
        }
    };
    let rows = (px.len() / rl.max(1)).min(oh);
    // in place when a target row fits in a source row (a grey picture to
    // RGB565 may not)
    if s.tw * s.bpp() <= rl && s.out_len() <= px.len() {
        for y in 0..rows {
            s.catch_up(y, &mut px);
            let row = &px[y * rl..(y + 1) * rl];
            s.add(y, |x| get(row, x));
        }
        Ok(s.finish(px))
    } else {
        let mut out = out_buf(tw, th, lim)?;
        for y in 0..rows {
            let row = &px[y * rl..(y + 1) * rl];
            s.row(y, &mut out, |x| get(row, x));
        }
        drop(px);
        Ok(s.finish(out))
    }
}

fn gif(data: &[u8], want: Option<(i32, i32)>, lim: &Limits, bg: [u8; 3]) -> Result<Img, String> {
    let mut opts = gif::DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::Indexed);
    if let Some(n) = std::num::NonZeroU64::new(lim.budget as u64) {
        opts.set_memory_limit(gif::MemoryLimit::Bytes(n));
    }
    let mut d = opts
        .read_info(Cursor::new(data))
        .map_err(|e| format!("GIF: {e}"))?;
    let (sw, sh) = (d.width() as usize, d.height() as usize);
    let (tw, th) = target_size(sw as i32, sh as i32, want, lim.max_w, lim.max_h);
    let need = sw
        .checked_mul(sh)
        .and_then(|a| {
            (tw as usize)
                .checked_mul(th as usize)
                .and_then(|b| b.checked_mul(lim.bpp()))
                .and_then(|b| a.checked_add(b))
        })
        .ok_or_else(|| too_big(usize::MAX, lim))?;
    if need > lim.budget {
        return Err(too_big(need, lim));
    }
    let global = d.global_palette().map(|p| p.to_vec());
    let f = d
        .read_next_frame()
        .map_err(|e| format!("GIF: {e}"))?
        .ok_or("GIF: no picture")?;
    let pal = f.palette.clone().or(global).unwrap_or_default();
    let (fl, ft, fw, fh) = (
        f.left as usize,
        f.top as usize,
        f.width as usize,
        f.height as usize,
    );
    let trans = f.transparent;
    let buf = &f.buffer;
    let mut s = Scaler::new(sw, sh, tw as usize, th as usize, bg, lim.pal);
    let mut out = out_buf(tw, th, lim)?;
    for y in 0..sh {
        s.row(y, &mut out, |x| {
            if x < fl || y < ft || x >= fl + fw || y >= ft + fh {
                return [0, 0, 0, 0];
            }
            let i = buf.get((y - ft) * fw + (x - fl)).copied().unwrap_or(0);
            if Some(i) == trans {
                return [0, 0, 0, 0];
            }
            let p = i as usize * 3;
            match pal.get(p..p + 3) {
                Some(c) => [c[0], c[1], c[2], 255],
                None => [0, 0, 0, 255],
            }
        });
    }
    Ok(s.finish(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px565(img: &Img, i: usize) -> u16 {
        u16::from_le_bytes([img.px[i * 2], img.px[i * 2 + 1]])
    }

    #[test]
    fn scaler_shrinks_and_dithers() {
        // a 100x50 mid-grey picture to 10x5: every pixel near grey, and
        // the dithering mixes neighbouring levels
        let mut s = Scaler::new(100, 50, 10, 5, [255, 255, 255], None);
        let mut out = vec![0u8; s.out_len()];
        for y in 0..50 {
            s.row(y, &mut out, |_| [100, 100, 100, 255]);
        }
        let img = s.finish(out);
        assert_eq!((img.w, img.h, img.px.len()), (10, 5, 100));
        let mut distinct = std::collections::HashSet::new();
        for i in 0..50 {
            let p = px565(&img, i);
            let r = (p >> 11) as i32 * 255 / 31;
            assert!((r - 100).abs() <= 9, "{r}");
            distinct.insert(p);
        }
        assert!(distinct.len() > 1);
    }

    #[test]
    fn transparent_is_background() {
        let mut s = Scaler::new(4, 4, 2, 2, [255, 255, 255], None);
        let mut out = vec![0u8; s.out_len()];
        for y in 0..4 {
            s.row(y, &mut out, |_| [0, 0, 0, 0]);
        }
        assert!(s.finish(out).px.iter().all(|&p| p == 0xFF));
    }

    #[test]
    fn in_place_matches_separate() {
        // the same picture reduced into its own buffer and into a new one
        let (sw, sh, tw, th) = (37usize, 29usize, 20usize, 13usize);
        let src: Vec<u8> = (0..sw * sh * 3).map(|i| (i * 7 % 251) as u8).collect();
        let pal = Palette::new(&[0x000000, 0xffffff, 0xff0000, 0x00ff00, 0x0000ff, 0x808080]);
        for p in [None, Some(&pal)] {
            let mut a = Scaler::new(sw, sh, tw, th, [255; 3], p);
            let mut out = vec![0u8; a.out_len()];
            for y in 0..sh {
                let row = &src[y * sw * 3..(y + 1) * sw * 3];
                a.row(y, &mut out, |x| {
                    [row[x * 3], row[x * 3 + 1], row[x * 3 + 2], 255]
                });
            }
            let a = a.finish(out);
            let mut b = Scaler::new(sw, sh, tw, th, [255; 3], p);
            let mut buf = src.clone();
            for y in 0..sh {
                b.catch_up(y, &mut buf);
                let row = &buf[y * sw * 3..(y + 1) * sw * 3];
                b.add(y, |x| [row[x * 3], row[x * 3 + 1], row[x * 3 + 2], 255]);
            }
            let b = b.finish(buf);
            assert_eq!(a.px, b.px);
            assert_eq!(a.indexed, p.is_some());
        }
    }

    #[test]
    fn palette_nearest() {
        let pal = Palette::new(&[0x000000, 0xffffff, 0xff0000]);
        assert_eq!(pal.nearest([250, 10, 10]), 2);
        assert_eq!(pal.nearest([240, 240, 240]), 1);
        let big: Vec<u32> = (0..64).map(|i| i * 0x040404).collect();
        let pal = Palette::new(&big);
        assert_eq!(pal.nearest([0, 0, 0]), 0);
        assert_eq!(pal.nearest([255, 255, 255]), 63);
    }

    #[test]
    fn sizes() {
        assert_eq!(target_size(2000, 1000, None, 400, 300), (400, 200));
        assert_eq!(target_size(100, 50, None, 400, 300), (100, 50));
        assert_eq!(target_size(1000, 1000, Some((50, 50)), 400, 300), (50, 50));
        assert_eq!(
            target_size(100, 100, Some((200, 200)), 400, 300),
            (100, 100)
        );
    }
}
