// SPDX-License-Identifier: MIT
//! Images, kept small. A picture is decoded a row at a time where the
//! format allows it (PNG; JPEG is scaled down while it is decoded, by 1/2,
//! 1/4 or 1/8), shrunk to its size on the page by averaging, put over the
//! page's background where it is transparent, and reduced to 16 bits a
//! pixel (RGB565) with Floyd-Steinberg dithering. So the memory an image
//! holds is two bytes a pixel of what is shown, not four of what was sent.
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

pub struct Img565 {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u16>,
}

pub struct Limits {
    pub max_w: i32,
    pub max_h: i32,
    /// bytes
    pub budget: usize,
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

/// Area-averaging downscaler with dithering to RGB565, fed source rows
/// from the top.
struct Scaler {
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
    out: Vec<u16>,
}

impl Scaler {
    fn new(sw: usize, sh: usize, tw: usize, th: usize, bg: [u8; 3]) -> Scaler {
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
            out: Vec::with_capacity(tw * th),
        }
    }

    /// Source row sy, as RGBA (alpha 255 for opaque formats).
    fn row(&mut self, sy: usize, px: impl Fn(usize) -> [u8; 4]) {
        if sy >= self.sh {
            return;
        }
        let ty = sy * self.th / self.sh;
        while ty > self.ty {
            self.emit();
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
        if sy + 1 == self.sh {
            while self.ty < self.th {
                self.emit();
            }
        }
    }

    /// Finish target row ty: average, dither, store.
    fn emit(&mut self) {
        if self.ty >= self.th {
            return;
        }
        let rows = self.rows_in.max(1);
        std::mem::swap(&mut self.err, &mut self.err_next);
        self.err_next.iter_mut().for_each(|e| *e = 0);
        for x in 0..self.tw {
            let n = self.cols[x].max(1) * rows;
            let mut rgb = [0u16; 3];
            for (c, out) in rgb.iter_mut().enumerate() {
                let v = if self.rows_in == 0 {
                    self.bg[c] as i32 // a target row no source row reached
                } else {
                    (self.acc[x * 3 + c] / n) as i32
                };
                let e = (x + 1) * 3 + c;
                let v = (v + self.err[e] / 16).clamp(0, 255);
                let levels = if c == 1 { 63 } else { 31 };
                let q = (v * levels + 127) / 255;
                let back = q * 255 / levels;
                let err = v - back;
                // Floyd-Steinberg: 7 right, 3 down-left, 5 down, 1 down-right (sixteenths)
                self.err[e + 3] += err * 7;
                self.err_next[e - 3] += err * 3;
                self.err_next[e] += err * 5;
                self.err_next[e + 3] += err;
                *out = q as u16;
            }
            self.out.push(rgb[0] << 11 | rgb[1] << 5 | rgb[2]);
        }
        self.acc.iter_mut().for_each(|a| *a = 0);
        self.rows_in = 0;
        self.ty += 1;
    }

    fn finish(mut self) -> Img565 {
        while self.ty < self.th {
            self.emit();
        }
        Img565 {
            w: self.tw as i32,
            h: self.th as i32,
            px: self.out,
        }
    }
}

/// Decode an image file into a picture of at most max_w x max_h.
pub fn decode(
    data: &[u8],
    want: Option<(i32, i32)>,
    lim: &Limits,
    bg: [u8; 3],
) -> Result<Img565, String> {
    if data.starts_with(b"\x89PNG") {
        png(data, want, lim, bg)
    } else if data.starts_with(&[0xFF, 0xD8]) {
        jpeg(data, want, lim, bg)
    } else if data.starts_with(b"GIF8") {
        gif(data, want, lim, bg)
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

fn png(data: &[u8], want: Option<(i32, i32)>, lim: &Limits, bg: [u8; 3]) -> Result<Img565, String> {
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
    let mut s = Scaler::new(sw, sh, tw as usize, th as usize, bg);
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
        if need + tw as usize * th as usize * 2 > lim.budget {
            return Err(too_big(need, lim));
        }
        let mut buf = vec![0u8; need];
        let info = r.next_frame(&mut buf).map_err(|e| format!("PNG: {e}"))?;
        let ls = info.line_size;
        for y in 0..sh {
            let row = &buf[y * ls..(y + 1) * ls];
            s.row(y, |x| get(row, x));
        }
    } else {
        if sw * ch * 3 + tw as usize * th as usize * 2 > lim.budget {
            return Err(too_big(sw * ch * 3, lim));
        }
        let mut y = 0;
        while let Some(row) = r.next_row().map_err(|e| format!("PNG: {e}"))? {
            let d = row.data();
            s.row(y, |x| get(d, x));
            y += 1;
        }
    }
    Ok(s.finish())
}

fn jpeg(
    data: &[u8],
    want: Option<(i32, i32)>,
    lim: &Limits,
    bg: [u8; 3],
) -> Result<Img565, String> {
    use jpeg_decoder::{CodingProcess, PixelFormat};
    let mut d = jpeg_decoder::Decoder::new(Cursor::new(data));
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
    // the decoder's buffers: the scaled planes and the output; a
    // progressive image also keeps every coefficient at full size
    let mut need = ow * oh * comps * 2 + tw as usize * th as usize * 2;
    if info.coding_process != CodingProcess::DctSequential {
        need += sw as usize * sh as usize * comps * 2;
    }
    if need > lim.budget {
        return Err(too_big(need, lim));
    }
    d.set_max_decoding_buffer_size(lim.budget);
    let px = d.decode().map_err(|e| format!("JPEG: {e}"))?;
    let mut s = Scaler::new(ow, oh, tw as usize, th as usize, bg);
    let fmt = info.pixel_format;
    for y in 0..oh {
        let row = &px[y * ow * comps..((y + 1) * ow * comps).min(px.len())];
        if row.len() < ow * comps {
            break;
        }
        s.row(y, |x| match fmt {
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
        });
    }
    Ok(s.finish())
}

fn gif(data: &[u8], want: Option<(i32, i32)>, lim: &Limits, bg: [u8; 3]) -> Result<Img565, String> {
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
    let need = sw * sh + tw as usize * th as usize * 2;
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
    let mut s = Scaler::new(sw, sh, tw as usize, th as usize, bg);
    for y in 0..sh {
        s.row(y, |x| {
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
    Ok(s.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaler_shrinks_and_dithers() {
        // a 100x50 mid-grey picture to 10x5: every pixel near grey, and
        // the dithering mixes neighbouring levels
        let mut s = Scaler::new(100, 50, 10, 5, [255, 255, 255]);
        for y in 0..50 {
            s.row(y, |_| [100, 100, 100, 255]);
        }
        let img = s.finish();
        assert_eq!((img.w, img.h, img.px.len()), (10, 5, 50));
        for &p in &img.px {
            let r = (p >> 11) as i32 * 255 / 31;
            assert!((r - 100).abs() <= 9, "{r}");
        }
        let distinct: std::collections::HashSet<u16> = img.px.iter().copied().collect();
        assert!(distinct.len() > 1);
    }

    #[test]
    fn transparent_is_background() {
        let mut s = Scaler::new(4, 4, 2, 2, [255, 255, 255]);
        for y in 0..4 {
            s.row(y, |_| [0, 0, 0, 0]);
        }
        assert!(s.finish().px.iter().all(|&p| p == 0xFFFF));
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
