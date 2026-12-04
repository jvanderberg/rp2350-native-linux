// SPDX-License-Identifier: MIT
//! Graphics contexts, pixmaps and the core drawing requests. Coordinates
//! come in X pixels and go out at device resolution; the shapes are drawn
//! at that resolution, not scaled up afterwards, which is what makes lines,
//! arcs and fills sharp on a high-density display.

use crate::proto::*;
use crate::raster::*;
use crate::server::{need, Server};
use std::rc::Rc;

pub const DEFAULT_FONT: u32 = 0x104;

#[derive(Clone)]
pub enum GcClip {
    None,
    Mask(PixRef),
    Rects(Vec<[i32; 4]>), // x, y, w, h in X pixels, from the clip origin
}

#[derive(Clone)]
pub struct Gc {
    pub func: u8,
    pub pm: u32,
    pub fg: u32,
    pub bg: u32,
    pub lw: i32,
    pub ls: u8,
    pub cap: u8,
    pub join: u8,
    pub fill: u8,
    pub rule: u8,
    pub tile: Option<PixRef>,
    pub stip: Option<PixRef>,
    pub tsx: i32,
    pub tsy: i32,
    pub font: u32,
    pub subw: u8,
    pub gexp: bool,
    pub cx: i32,
    pub cy: i32,
    pub clip: GcClip,
    pub dash_off: i32,
    pub dashes: Vec<u8>,
    pub arc_mode: u8,
    pub depth: u8,
}

impl Gc {
    pub fn new(depth: u8) -> Gc {
        Gc {
            func: 3,
            pm: !0,
            fg: 0,
            bg: 1,
            lw: 0,
            ls: 0,
            cap: 1,
            join: 0,
            fill: 0,
            rule: 0,
            tile: None,
            stip: None,
            tsx: 0,
            tsy: 0,
            font: DEFAULT_FONT,
            subw: 0,
            gexp: true,
            cx: 0,
            cy: 0,
            clip: GcClip::None,
            dash_off: 0,
            dashes: vec![4, 4],
            arc_mode: 1,
            depth,
        }
    }
}

type P = (f64, f64);

impl Server {
    fn set_gc_values(&mut self, gc: &mut Gc, mask: u32, vals: &[u8]) -> XRes {
        let mut i = 0;
        for bit in 0..23 {
            if mask & (1 << bit) == 0 {
                continue;
            }
            let v = g32(vals, i * 4);
            i += 1;
            match bit {
                0 => gc.func = (v & 15) as u8,
                1 => gc.pm = v,
                2 => gc.fg = v,
                3 => gc.bg = v,
                4 => gc.lw = v as u16 as i32,
                5 => gc.ls = v as u8,
                6 => gc.cap = v as u8,
                7 => gc.join = v as u8,
                8 => gc.fill = v as u8,
                9 => gc.rule = v as u8,
                10 => gc.tile = Some(self.pixmaps.get(&v).ok_or(err(BAD_PIXMAP, v))?.clone()),
                11 => gc.stip = Some(self.pixmaps.get(&v).ok_or(err(BAD_PIXMAP, v))?.clone()),
                12 => gc.tsx = v as i16 as i32,
                13 => gc.tsy = v as i16 as i32,
                14 => {
                    if !self.fonts.contains_key(&v) {
                        return Err(err(BAD_FONT, v));
                    }
                    gc.font = v
                }
                15 => gc.subw = v as u8,
                16 => gc.gexp = v & 1 != 0,
                17 => gc.cx = v as i16 as i32,
                18 => gc.cy = v as i16 as i32,
                19 => {
                    gc.clip = if v == 0 {
                        GcClip::None
                    } else {
                        GcClip::Mask(self.pixmaps.get(&v).ok_or(err(BAD_PIXMAP, v))?.clone())
                    }
                }
                20 => gc.dash_off = v as u16 as i32,
                21 => {
                    if v & 255 == 0 {
                        return Err(err(BAD_VALUE, v));
                    }
                    gc.dashes = vec![v as u8]
                }
                22 => gc.arc_mode = v as u8,
                _ => {}
            }
        }
        Ok(())
    }

    /// The pixels of a drawable, and the window it is, if it is one.
    pub fn drawable(&self, id: u32) -> Result<(PixRef, Option<u32>), XErr> {
        if let Some(w) = self.wins.get(&id) {
            if w.input_only {
                return Err(err(BAD_MATCH, id));
            }
            return Ok((
                w.pix.clone().unwrap_or_else(|| self.dummy.clone()),
                Some(id),
            ));
        }
        if let Some(p) = self.pixmaps.get(&id) {
            return Ok((p.clone(), None));
        }
        Err(err(BAD_DRAWABLE, id))
    }

    fn gc(&self, id: u32) -> Result<Gc, XErr> {
        self.gcs.get(&id).cloned().ok_or(err(BAD_GC, id))
    }

    /// How a GC paints: its fill as the source, its clip at device resolution.
    pub fn paint_of(&self, gc: &Gc) -> Paint {
        let s = self.scale;
        let src = match gc.fill {
            1 => match &gc.tile {
                Some(t) => Src::Tile {
                    p: t.clone(),
                    ox: gc.tsx * s,
                    oy: gc.tsy * s,
                },
                None => Src::Solid(gc.fg),
            },
            2 | 3 => match &gc.stip {
                Some(t) => Src::Stip {
                    p: t.clone(),
                    ox: gc.tsx * s,
                    oy: gc.tsy * s,
                    fg: gc.fg,
                    bg: if gc.fill == 3 { Some(gc.bg) } else { None },
                    plane: 1,
                },
                None => Src::Solid(gc.fg),
            },
            _ => Src::Solid(gc.fg),
        };
        Paint {
            func: gc.func,
            pm: gc.pm,
            src,
            clip: self.clip_of(gc),
        }
    }

    pub fn clip_of(&self, gc: &Gc) -> Clip {
        let s = self.scale;
        match &gc.clip {
            GcClip::None => Clip::default(),
            GcClip::Mask(m) => Clip {
                rects: None,
                mask: Some((m.clone(), gc.cx * s, gc.cy * s)),
            },
            GcClip::Rects(rs) => Clip {
                rects: Some(
                    rs.iter()
                        .map(|r| {
                            [
                                (gc.cx + r[0]) * s,
                                (gc.cy + r[1]) * s,
                                (gc.cx + r[0] + r[2]) * s,
                                (gc.cy + r[1] + r[3]) * s,
                            ]
                        })
                        .collect(),
                ),
                mask: None,
            },
        }
    }

    /// Paint spans onto drawable d through paint, and note the damage.
    pub fn paint_spans(
        &mut self,
        pix: &PixRef,
        win: Option<u32>,
        mut paint: Paint,
        spans: &[(i32, i32, i32)],
    ) {
        if spans.is_empty() {
            return;
        }
        if let Some(w) = win {
            self.paint_win(w, paint, crate::layout::Marks::Spans(spans));
            return;
        }
        paint.untangle(pix);
        paint.spans(&mut pix.borrow_mut(), spans);
    }

    pub fn draw_request(&mut self, cid: u32, rq: &[u8]) -> XRes {
        let s = self.scale;
        match rq[0] {
            53 => {
                need(rq, 16)?;
                let (depth, pid, d, w, h) = (
                    rq[1],
                    g32(rq, 4),
                    g32(rq, 8),
                    g16(rq, 12) as i32,
                    g16(rq, 14) as i32,
                );
                self.new_id(cid, pid)?;
                self.drawable(d).or_else(|e| {
                    if self.wins.contains_key(&d) {
                        Ok((self.dummy.clone(), None))
                    } else {
                        Err(e)
                    }
                })?;
                if w == 0 || h == 0 {
                    return Err(err(BAD_VALUE, 0));
                }
                if !matches!(depth, 1 | 4 | 8 | 15 | 16 | 24 | 32)
                    && depth != crate::visual::get().depth
                {
                    return Err(err(BAD_VALUE, depth as u32));
                }
                self.pixmaps.insert(pid, Pix::new_ref(w, h, depth, s));
                Ok(())
            }
            54 => {
                need(rq, 8)?;
                let p = g32(rq, 4);
                self.pixmaps.remove(&p).ok_or(err(BAD_PIXMAP, p))?;
                Ok(())
            }
            55 => {
                need(rq, 16)?;
                let (id, d) = (g32(rq, 4), g32(rq, 8));
                self.new_id(cid, id)?;
                let (pix, _) = self.drawable(d).or_else(|_| {
                    if self.wins.contains_key(&d) {
                        Ok((self.dummy.clone(), None))
                    } else {
                        Err(err(BAD_DRAWABLE, d))
                    }
                })?;
                let depth = pix.borrow().depth;
                let mut gc = Gc::new(depth);
                self.set_gc_values(&mut gc, g32(rq, 12), &rq[16..])?;
                self.gcs.insert(id, gc);
                Ok(())
            }
            56 => {
                need(rq, 12)?;
                let id = g32(rq, 4);
                let mut gc = self.gc(id)?;
                self.set_gc_values(&mut gc, g32(rq, 8), &rq[12..])?;
                self.gcs.insert(id, gc);
                Ok(())
            }
            57 => {
                need(rq, 16)?;
                let (src, dst, mask) = (self.gc(g32(rq, 4))?, g32(rq, 8), g32(rq, 12));
                let mut d = self.gc(dst)?;
                let b = |bit: u32| mask & (1 << bit) != 0;
                if b(0) {
                    d.func = src.func
                }
                if b(1) {
                    d.pm = src.pm
                }
                if b(2) {
                    d.fg = src.fg
                }
                if b(3) {
                    d.bg = src.bg
                }
                if b(4) {
                    d.lw = src.lw
                }
                if b(5) {
                    d.ls = src.ls
                }
                if b(6) {
                    d.cap = src.cap
                }
                if b(7) {
                    d.join = src.join
                }
                if b(8) {
                    d.fill = src.fill
                }
                if b(9) {
                    d.rule = src.rule
                }
                if b(10) {
                    d.tile = src.tile.clone()
                }
                if b(11) {
                    d.stip = src.stip.clone()
                }
                if b(12) {
                    d.tsx = src.tsx
                }
                if b(13) {
                    d.tsy = src.tsy
                }
                if b(14) {
                    d.font = src.font
                }
                if b(15) {
                    d.subw = src.subw
                }
                if b(16) {
                    d.gexp = src.gexp
                }
                if b(17) {
                    d.cx = src.cx
                }
                if b(18) {
                    d.cy = src.cy
                }
                if b(19) {
                    d.clip = src.clip.clone()
                }
                if b(20) {
                    d.dash_off = src.dash_off
                }
                if b(21) {
                    d.dashes = src.dashes.clone()
                }
                if b(22) {
                    d.arc_mode = src.arc_mode
                }
                self.gcs.insert(dst, d);
                Ok(())
            }
            58 => {
                need(rq, 12)?;
                let (id, off, n) = (g32(rq, 4), g16(rq, 8), g16(rq, 10) as usize);
                need(rq, 12 + n)?;
                let gc = self.gcs.get_mut(&id).ok_or(err(BAD_GC, id))?;
                if n == 0 || rq[12..12 + n].contains(&0) {
                    return Err(err(BAD_VALUE, 0));
                }
                gc.dash_off = off as i32;
                gc.dashes = rq[12..12 + n].to_vec();
                Ok(())
            }
            59 => {
                need(rq, 12)?;
                let id = g32(rq, 4);
                let gc = self.gcs.get_mut(&id).ok_or(err(BAD_GC, id))?;
                gc.cx = gi16(rq, 8);
                gc.cy = gi16(rq, 10);
                let n = (rq.len() - 12) / 8;
                gc.clip = GcClip::Rects(
                    (0..n)
                        .map(|i| {
                            let o = 12 + 8 * i;
                            [
                                gi16(rq, o),
                                gi16(rq, o + 2),
                                g16(rq, o + 4) as i32,
                                g16(rq, o + 6) as i32,
                            ]
                        })
                        .collect(),
                );
                Ok(())
            }
            60 => {
                need(rq, 8)?;
                let id = g32(rq, 4);
                self.gcs.remove(&id).ok_or(err(BAD_GC, id))?;
                Ok(())
            }
            61 => self.clear_area(rq),
            62 => self.copy_area(cid, rq, false),
            63 => self.copy_area(cid, rq, true),
            64..=71 => self.shape_request(rq),
            72 => self.put_image(rq),
            73 => self.get_image(cid, rq),
            _ => Err(err(BAD_REQUEST, 0)),
        }
    }

    fn clear_area(&mut self, rq: &[u8]) -> XRes {
        need(rq, 16)?;
        let win = g32(rq, 4);
        let w = self.wins.get(&win).ok_or(err(BAD_WINDOW, win))?;
        if w.input_only {
            return Err(err(BAD_MATCH, win));
        }
        let (x, y) = (gi16(rq, 8), gi16(rq, 10));
        let mut cw = g16(rq, 12) as i32;
        let mut ch = g16(rq, 14) as i32;
        if cw == 0 {
            cw = (w.w - x).max(0);
        }
        if ch == 0 {
            ch = (w.h - y).max(0);
        }
        self.paint_bg(win, x, y, cw, ch);
        if rq[1] != 0 {
            let mut e = event(EXPOSE);
            s32(&mut e, 4, win);
            s16(&mut e, 8, x as u16);
            s16(&mut e, 10, y as u16);
            s16(&mut e, 12, cw as u16);
            s16(&mut e, 14, ch as u16);
            self.deliver(win, EXPOSURE_MASK, &e);
        }
        Ok(())
    }

    fn copy_area(&mut self, cid: u32, rq: &[u8], plane: bool) -> XRes {
        need(rq, if plane { 32 } else { 28 })?;
        let (src, dst, gcid) = (g32(rq, 4), g32(rq, 8), g32(rq, 12));
        let (sx, sy, dx, dy) = (gi16(rq, 16), gi16(rq, 18), gi16(rq, 20), gi16(rq, 22));
        let (w, h) = (g16(rq, 24) as i32, g16(rq, 26) as i32);
        let (sp, swin) = self.drawable(src)?;
        let (dp, dwin) = self.drawable(dst)?;
        let gc = self.gc(gcid)?;
        let bitplane = if plane { g32(rq, 28) } else { 0 };
        if plane && (bitplane == 0 || bitplane & (bitplane - 1) != 0) {
            return Err(err(BAD_VALUE, bitplane));
        }
        if !plane && sp.borrow().depth != dp.borrow().depth && !Rc::ptr_eq(&sp, &self.dummy) {
            return Err(err(BAD_MATCH, 0));
        }
        let s = self.scale;
        // the part of the source that exists
        let (spw, sph) = {
            let p = sp.borrow();
            (p.pw, p.ph)
        };
        let (x0, y0) = ((sx * s).max(0), (sy * s).max(0));
        let (x1, y1) = (((sx + w) * s).min(spw), ((sy + h) * s).min(sph));
        let dummy = Rc::ptr_eq(&sp, &self.dummy) || Rc::ptr_eq(&dp, &self.dummy);
        let plain = !plane && !dummy && gc.func == 3 && matches!(gc.clip, GcClip::None) && {
            let dm = depth_mask(dp.borrow().depth);
            gc.pm & dm == dm
        };
        // a window's pixels are on the screen where it can be seen
        let (sp, sax, say) = match swin.filter(|_| !dummy) {
            Some(w) => self.win_source(w).unwrap_or((sp, 0, 0)),
            None => (sp, 0, 0),
        };
        if plain && x0 < x1 && y0 < y1 {
            // a plain copy (what scrolling and double buffering are): row by
            // row, with no snapshot of the source, to each part of the
            // destination
            let (ox, oy) = (dx * s - sx * s, dy * s - sy * s);
            let dests = match dwin {
                Some(w) => self.win_dests(w),
                None => vec![(dp.clone(), 0, 0, None)],
            };
            let r = [x0 + sax, y0 + say, x1 + sax, y1 + say];
            for (pix, dax, day, clip) in dests {
                let off = (ox + dax - sax, oy + day - say);
                let on_screen = Rc::ptr_eq(&pix, &self.screen);
                match clip {
                    None => copy_rows(&sp, &pix, r, off),
                    Some(mut cs) => {
                        // moving down, the lower parts first (one screen)
                        cs.sort_by_key(|c| if off.1 > 0 { -c[1] } else { c[1] });
                        for c in cs {
                            let part = crate::region::isect(
                                r,
                                [c[0] - off.0, c[1] - off.1, c[2] - off.0, c[3] - off.1],
                            );
                            if crate::region::is_empty(part) {
                                continue;
                            }
                            copy_rows(&sp, &pix, part, off);
                            if on_screen {
                                self.dirty_rows.push((part[1] + off.1, part[3] + off.1));
                            }
                        }
                    }
                }
            }
        } else if x0 < x1 && y0 < y1 {
            let (ox, oy) = (dx * s - sx * s, dy * s - sy * s);
            if plane {
                let mut paint = self.paint_of(&gc);
                paint.src = Src::Stip {
                    p: sp.clone(),
                    ox: ox - sax,
                    oy: oy - say,
                    fg: gc.fg,
                    bg: Some(gc.bg),
                    plane: bitplane,
                };
                let spans: Vec<(i32, i32, i32)> =
                    (y0 + oy..y1 + oy).map(|y| (y, x0 + ox, x1 + ox)).collect();
                self.paint_spans(&dp, dwin, paint, &spans);
            } else {
                // A snapshot of the source, as source and destination may
                // overlap: a band of rows at a time (the board's process
                // has 4 MiB), the bands in the order that reads each before
                // it is written over.
                const BAND: i32 = 16;
                let mut bands: Vec<i32> = (y0..y1).step_by(BAND as usize).collect();
                if (Rc::ptr_eq(&sp, &dp) || (swin.is_some() && swin == dwin)) && oy > 0 {
                    bands.reverse();
                }
                for b0 in bands {
                    let b1 = (b0 + BAND).min(y1);
                    let d = {
                        let p = sp.borrow();
                        let mut d = Vec::with_capacity(((x1 - x0) * (b1 - b0)) as usize);
                        for y in b0..b1 {
                            p.d.read(
                                ((y + say) * p.pw + x0 + sax) as usize,
                                (x1 - x0) as usize,
                                &mut d,
                            );
                        }
                        d
                    };
                    let mut paint = self.paint_of(&gc);
                    paint.src = Src::Img {
                        d: Rc::new(d),
                        w: x1 - x0,
                        h: b1 - b0,
                        x0: x0 + ox,
                        y0: b0 + oy,
                    };
                    let spans: Vec<(i32, i32, i32)> =
                        (b0 + oy..b1 + oy).map(|y| (y, x0 + ox, x1 + ox)).collect();
                    self.paint_spans(&dp, dwin, paint, &spans);
                }
            }
        }
        if gc.gexp {
            // every drawable is fully backed: nothing to expose
            let mut e = event(NO_EXPOSE);
            s32(&mut e, 4, dst);
            s16(&mut e, 8, 0);
            e[10] = rq[0];
            self.send_event(cid, &e);
        }
        Ok(())
    }

    fn shape_request(&mut self, rq: &[u8]) -> XRes {
        need(rq, 12)?;
        let (d, gcid) = (g32(rq, 4), g32(rq, 8));
        let (pix, win) = self.drawable(d)?;
        let gc = self.gc(gcid)?;
        let s = self.scale as f64;
        let (pw, ph) = {
            let p = pix.borrow();
            (p.pw, p.ph)
        };
        let body = &rq[12..];
        let shorts = |o: usize| gi16(body, o) as f64;
        let mut spans: Vec<(i32, i32, i32)> = Vec::new();
        match rq[0] {
            64 => {
                // PolyPoint
                let rel = rq[1] == 1;
                let (mut lx, mut ly) = (0.0, 0.0);
                for i in 0..body.len() / 4 {
                    let (mut x, mut y) = (shorts(4 * i), shorts(4 * i + 2));
                    if rel && i > 0 {
                        x += lx;
                        y += ly;
                    }
                    lx = x;
                    ly = y;
                    let (px, py) = ((x * s) as i32, (y * s) as i32);
                    for r in py..py + s as i32 {
                        spans.push((r, px, px + s as i32));
                    }
                }
            }
            65 => {
                // PolyLine
                let rel = rq[1] == 1;
                let mut pts = Vec::new();
                for i in 0..body.len() / 4 {
                    let (mut x, mut y) = (shorts(4 * i), shorts(4 * i + 2));
                    if rel && i > 0 {
                        let l: P = *pts.last().unwrap();
                        x += l.0;
                        y += l.1;
                    }
                    pts.push((x, y));
                }
                let closed = pts.len() > 2 && pts[0] == *pts.last().unwrap();
                return self.stroke_paths(&pix, win, &gc, vec![(pts, closed)]);
            }
            66 => {
                // PolySegment
                let paths = (0..body.len() / 8)
                    .map(|i| {
                        (
                            vec![
                                (shorts(8 * i), shorts(8 * i + 2)),
                                (shorts(8 * i + 4), shorts(8 * i + 6)),
                            ],
                            false,
                        )
                    })
                    .collect();
                return self.stroke_paths(&pix, win, &gc, paths);
            }
            67 => {
                // PolyRectangle
                let paths = (0..body.len() / 8)
                    .map(|i| {
                        let (x, y, w, h) = (
                            shorts(8 * i),
                            shorts(8 * i + 2),
                            g16(body, 8 * i + 4) as f64,
                            g16(body, 8 * i + 6) as f64,
                        );
                        (vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)], true)
                    })
                    .collect();
                return self.stroke_paths(&pix, win, &gc, paths);
            }
            68 => {
                // PolyArc: the line runs through pixel centers
                let mut paths = Vec::new();
                let mut ring = Vec::new();
                for i in 0..body.len() / 12 {
                    let o = 12 * i;
                    let (x, y, w, h) = (
                        shorts(o),
                        shorts(o + 2),
                        g16(body, o + 4) as f64,
                        g16(body, o + 6) as f64,
                    );
                    let (a1, a2) = (gi16(body, o + 8), gi16(body, o + 10));
                    if a2.abs() >= 360 * 64 && gc.ls == 0 {
                        // a whole ellipse, solid: the filled one less the
                        // one inside it, in integers
                        let si = self.scale as i64;
                        let (x, y, w, h) = (
                            gi16(body, o) as i64,
                            gi16(body, o + 2) as i64,
                            g16(body, o + 4) as i64,
                            g16(body, o + 6) as i64,
                        );
                        let lw = (gc.lw as i64).max(1);
                        let (a, b) = (lw / 2, lw - lw / 2);
                        ring_spans(
                            [
                                (x - a) * si,
                                (y - a) * si,
                                (w + 1 + 2 * a) * si,
                                (h + 1 + 2 * a) * si,
                            ],
                            [
                                (x + b) * si,
                                (y + b) * si,
                                (w + 1 - 2 * b) * si,
                                (h + 1 - 2 * b) * si,
                            ],
                            ph,
                            &mut ring,
                        );
                        continue;
                    }
                    let pts = arc_points(
                        (x + w / 2.0) * s,
                        (y + h / 2.0) * s,
                        w / 2.0 * s,
                        h / 2.0 * s,
                        a1,
                        a2,
                    );
                    // back to X pixels (stroke_paths scales); offset by half a pixel there
                    let pts: Vec<P> = pts.into_iter().map(|(px, py)| (px / s, py / s)).collect();
                    paths.push((pts, a2.abs() >= 360 * 64));
                }
                if !ring.is_empty() {
                    let paint = self.paint_of(&gc);
                    self.paint_spans(&pix, win, paint, &ring);
                }
                if paths.is_empty() {
                    return Ok(());
                }
                return self.stroke_paths(&pix, win, &gc, paths);
            }
            69 => {
                // FillPoly
                let rel = g8(body, 1) == 1;
                let mut pts: Vec<P> = Vec::new();
                for i in 0..(body.len() - 4) / 4 {
                    let (mut x, mut y) = (shorts(4 + 4 * i), shorts(6 + 4 * i));
                    if rel && i > 0 {
                        let l = *pts.last().unwrap();
                        x += l.0 / s;
                        y += l.1 / s;
                    }
                    pts.push((x * s, y * s));
                }
                spans = poly_spans(&[pts], gc.rule == 0, pw, ph);
            }
            70 => {
                // PolyFillRectangle
                let si = s as i32;
                for i in 0..body.len() / 8 {
                    let (x, y, w, h) = (
                        gi16(body, 8 * i),
                        gi16(body, 8 * i + 2),
                        g16(body, 8 * i + 4) as i32,
                        g16(body, 8 * i + 6) as i32,
                    );
                    let (ya, yb) = ((y * si).max(0), ((y + h) * si).min(ph));
                    let (xa, xb) = ((x * si).max(0), ((x + w) * si).min(pw));
                    if xa < xb {
                        for r in ya..yb {
                            spans.push((r, xa, xb));
                        }
                    }
                }
            }
            71 => {
                // PolyFillArc
                let mut polys = Vec::new();
                for i in 0..body.len() / 12 {
                    let o = 12 * i;
                    let (x, y, w, h) = (
                        shorts(o),
                        shorts(o + 2),
                        g16(body, o + 4) as f64,
                        g16(body, o + 6) as f64,
                    );
                    let (a1, a2) = (gi16(body, o + 8), gi16(body, o + 10));
                    if a2.abs() >= 360 * 64 {
                        // a whole ellipse: a span a row, in integers
                        let si = self.scale as i64;
                        let (x, y) = (gi16(body, o) as i64, gi16(body, o + 2) as i64);
                        let (w, h) = (g16(body, o + 4) as i64, g16(body, o + 6) as i64);
                        ellipse_spans(x * si, y * si, w * si, h * si, ph, &mut spans);
                        continue;
                    }
                    let (cx, cy) = ((x + w / 2.0) * s, (y + h / 2.0) * s);
                    let mut pts = arc_points(cx, cy, w / 2.0 * s, h / 2.0 * s, a1, a2);
                    if a2.abs() < 360 * 64 && gc.arc_mode == 1 {
                        pts.push((cx, cy));
                    }
                    polys.push(orient(pts));
                }
                if !polys.is_empty() {
                    spans.extend(poly_spans(&polys, false, pw, ph));
                }
            }
            _ => {}
        }
        let paint = self.paint_of(&gc);
        self.paint_spans(&pix, win, paint, &spans);
        Ok(())
    }

    /// Lines through paths of points (X pixels), in the GC's width, style,
    /// caps and joins; each pixel is painted once.
    fn stroke_paths(
        &mut self,
        pix: &PixRef,
        win: Option<u32>,
        gc: &Gc,
        paths: Vec<(Vec<P>, bool)>,
    ) -> XRes {
        let s = self.scale as f64;
        let (pw, ph) = {
            let p = pix.borrow();
            (p.pw, p.ph)
        };
        if gc.lw <= 1 && gc.ls == 0 {
            // thin and solid: Bresenham in integers (no FPU on the board)
            let spans = thin_spans(&paths, gc.cap == 0, self.scale, pw, ph);
            let paint = self.paint_of(gc);
            self.paint_spans(pix, win, paint, &spans);
            return Ok(());
        }
        let width = if gc.lw == 0 { s } else { gc.lw as f64 * s };
        // thin lines include their last point; wide ones end as the cap says
        let cap = if gc.lw <= 1 && gc.cap != 0 { 3 } else { gc.cap };
        let mut on = Vec::new();
        let mut off = Vec::new();
        for (pts, closed) in paths {
            let dev: Vec<P> = pts
                .iter()
                .map(|&(x, y)| ((x + 0.5) * s, (y + 0.5) * s))
                .collect();
            if gc.ls == 0 {
                on.extend(stroke(&dev, closed, width, cap, gc.join));
            } else {
                let mut d = dev.clone();
                if closed && !d.is_empty() {
                    d.push(d[0]);
                }
                let dash: Vec<f64> = gc.dashes.iter().map(|&x| x as f64 * s).collect();
                for (k, piece) in dash_pieces(&d, &dash, gc.dash_off as f64 * s)
                    .into_iter()
                    .enumerate()
                {
                    let target = if k % 2 == 0 { &mut on } else { &mut off };
                    target.extend(stroke(
                        &piece,
                        false,
                        width,
                        if gc.cap == 0 { 1 } else { gc.cap },
                        gc.join,
                    ));
                }
            }
        }
        let paint = self.paint_of(gc);
        let spans = poly_spans(&on, false, pw, ph);
        self.paint_spans(pix, win, paint, &spans);
        if gc.ls == 2 && !off.is_empty() {
            // DoubleDash: the gaps in the background colour
            let mut p2 = self.paint_of(gc);
            p2.src = Src::Solid(gc.bg);
            let spans = poly_spans(&off, false, pw, ph);
            self.paint_spans(pix, win, p2, &spans);
        }
        Ok(())
    }

    fn put_image(&mut self, rq: &[u8]) -> XRes {
        need(rq, 24)?;
        let (format, d, gcid) = (rq[1], g32(rq, 4), g32(rq, 8));
        let (w, h, dx, dy, lpad, depth) = (
            g16(rq, 12) as i32,
            g16(rq, 14) as i32,
            gi16(rq, 16),
            gi16(rq, 18),
            rq[20] as i32,
            rq[21],
        );
        let (pix, win) = self.drawable(d)?;
        let gc = self.gc(gcid)?;
        let ddepth = pix.borrow().depth;
        if w == 0 || h == 0 {
            return Ok(());
        }
        let data = &rq[24..];
        let bit_rows = |pad: i32| pad4(((w + pad + 7) / 8) as usize);
        // how the rows are stored: (bytes a row, how to read pixel x of a row)
        let stride = match (format, depth) {
            (0, 1) | (1, 1) | (2, 1) => {
                if format != 0 && ddepth != 1 {
                    return Err(err(BAD_MATCH, 0));
                }
                bit_rows(lpad)
            }
            (2, 2) | (2, 4) | (2, 8) | (2, 15) | (2, 16) | (2, 24) | (2, 32) => {
                if ddepth != depth {
                    return Err(err(BAD_MATCH, 0));
                }
                // 8 bits a pixel for depths 2, 4 and 8, 16 for 15 and 16
                pad4(
                    w as usize
                        * if depth > 16 {
                            4
                        } else if depth > 8 {
                            2
                        } else {
                            1
                        },
                )
            }
            _ => return Err(err(BAD_MATCH, 0)),
        };
        need(data, stride * h as usize)?;
        let m = depth_mask(depth);
        let pixel = |row: &[u8], x: usize| -> u32 {
            match depth {
                1 => {
                    let b = x + lpad as usize;
                    let bit = (row[b / 8] >> (b % 8) & 1) as u32;
                    if format == 0 {
                        if bit != 0 {
                            gc.fg
                        } else {
                            gc.bg
                        }
                    } else {
                        bit
                    }
                }
                24 | 32 => g32(row, x * 4),
                9..=16 => g16(row, x * 2) as u32 & m,
                _ => row[x] as u32 & m,
            }
        };
        let s = self.scale;
        let (pw, ph) = {
            let p = pix.borrow();
            (p.pw, p.ph)
        };
        let x0 = (dx * s).max(0);
        let x1 = ((dx + w) * s).min(pw);
        if x0 >= x1 {
            return Ok(());
        }
        // a band of rows at a time, in device pixels: the image as u32s
        // would be four times the request (the board's process has 4 MiB)
        const BAND: i32 = 16;
        let iw = w * s;
        let mut y = 0;
        while y < h {
            let bh = BAND.min(h - y);
            let mut img = vec![0u32; (iw * bh * s) as usize];
            for r in 0..bh {
                let row = &data[(y + r) as usize * stride..(y + r + 1) as usize * stride];
                for x in 0..w {
                    let v = pixel(row, x as usize);
                    for sy in 0..s {
                        let o = ((r * s + sy) * iw + x * s) as usize;
                        img[o..o + s as usize].fill(v);
                    }
                }
            }
            let mut paint = self.paint_of(&gc);
            let by = (dy + y) * s;
            paint.src = Src::Img {
                d: Rc::new(img),
                w: iw,
                h: bh * s,
                x0: dx * s,
                y0: by,
            };
            let spans: Vec<(i32, i32, i32)> = (by.max(0)..(by + bh * s).min(ph))
                .map(|yy| (yy, x0, x1))
                .collect();
            if !spans.is_empty() {
                self.paint_spans(&pix, win, paint, &spans);
            }
            y += bh;
        }
        Ok(())
    }

    fn get_image(&mut self, cid: u32, rq: &[u8]) -> XRes {
        need(rq, 20)?;
        let (format, d) = (rq[1], g32(rq, 4));
        let (x, y, w, h, pm) = (
            gi16(rq, 8),
            gi16(rq, 10),
            g16(rq, 12) as i32,
            g16(rq, 14) as i32,
            g32(rq, 16),
        );
        let (pix, win) = self.drawable(d)?;
        {
            let p = pix.borrow();
            if x < 0 || y < 0 || x + w > p.w || y + h > p.h {
                return Err(err(BAD_MATCH, 0));
            }
        }
        // a window's pixels are on the screen where it can be seen
        let (src, ax, ay) = match win {
            Some(wn) if !Rc::ptr_eq(&pix, &self.dummy) => {
                self.win_source(wn).unwrap_or((pix.clone(), 0, 0))
            }
            _ => (pix.clone(), 0, 0),
        };
        let p = pix.borrow();
        let sp = src.borrow();
        let s = self.scale;
        // the middle of each X pixel's square
        let at = |px: i32, py: i32| sp.at(px * s + s / 2 + ax, py * s + s / 2 + ay) & pm;
        let mut r = vec![0u8; 32];
        r[1] = p.depth;
        s32(&mut r, 8, if win.is_some() { VISUAL } else { 0 });
        match (format, p.depth) {
            (2, 24) | (2, 32) => {
                for yy in y..y + h {
                    for xx in x..x + w {
                        p32(&mut r, at(xx, yy));
                    }
                }
            }
            (2, 2) | (2, 4) | (2, 8) => {
                for yy in y..y + h {
                    for xx in x..x + w {
                        p8(&mut r, at(xx, yy) as u8);
                    }
                    pad(&mut r);
                }
            }
            (2, 15) | (2, 16) => {
                for yy in y..y + h {
                    for xx in x..x + w {
                        p16(&mut r, at(xx, yy) as u16);
                    }
                    pad(&mut r);
                }
            }
            (_, 1) => {
                let stride = pad4(((w + 7) / 8) as usize);
                for yy in y..y + h {
                    let mut row = vec![0u8; stride];
                    for xx in 0..w {
                        if at(x + xx, yy) & 1 != 0 {
                            row[xx as usize / 8] |= 1 << (xx % 8);
                        }
                    }
                    r.extend_from_slice(&row);
                }
            }
            _ => return Err(err(BAD_MATCH, 0)),
        }
        drop(p);
        self.reply(cid, r);
        Ok(())
    }
}

/// Copy the device pixels r (x0, y0, x1, y1) of src to dst, moved by
/// (ox, oy), clipped to dst; src and dst may be the same buffer.
/// An ellipse outline: the spans of the one in box `outer` (x, y, w, h,
/// device pixels) that aren't in the one in `inner`.
fn ring_spans(outer: [i64; 4], inner: [i64; 4], ph: i32, out: &mut Vec<(i32, i32, i32)>) {
    let (mut o, mut i) = (Vec::new(), Vec::new());
    ellipse_spans(outer[0], outer[1], outer[2], outer[3], ph, &mut o);
    ellipse_spans(inner[0], inner[1], inner[2], inner[3], ph, &mut i);
    let mut k = 0;
    for (y, a, b) in o {
        while k < i.len() && i[k].0 < y {
            k += 1;
        }
        match i.get(k).filter(|s| s.0 == y) {
            Some(&(_, c, d)) if c < d => {
                if a < c {
                    out.push((y, a, c.min(b)));
                }
                if d < b {
                    out.push((y, d.max(a), b));
                }
            }
            _ => out.push((y, a, b)),
        }
    }
}

/// Thin solid lines through paths of points (X pixels), Bresenham's, as
/// device spans; each pixel once. A path's last point is left out with
/// CapNotLast (`not_last`), as are the joins' (the next segment has them).
fn thin_spans(
    paths: &[(Vec<P>, bool)],
    not_last: bool,
    scale: i32,
    pw: i32,
    ph: i32,
) -> Vec<(i32, i32, i32)> {
    let mut px: Vec<(i32, i32)> = Vec::new();
    for (pts, closed) in paths {
        let ip: Vec<(i32, i32)> = pts
            .iter()
            .map(|&(x, y)| (x.round() as i32, y.round() as i32))
            .collect();
        if ip.is_empty() {
            continue;
        }
        let mut segs: Vec<((i32, i32), (i32, i32))> = ip.windows(2).map(|w| (w[0], w[1])).collect();
        if *closed && ip.len() > 2 && ip[0] != ip[ip.len() - 1] {
            segs.push((ip[ip.len() - 1], ip[0]));
        }
        for ((x0, y0), (x1, y1)) in segs {
            let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
            let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
            let (mut x, mut y, mut e) = (x0, y0, dx + dy);
            while (x, y) != (x1, y1) {
                px.push((y, x));
                let e2 = 2 * e;
                if e2 >= dy {
                    e += dy;
                    x += sx;
                }
                if e2 <= dx {
                    e += dx;
                    y += sy;
                }
            }
        }
        if !*closed && !not_last || ip.len() == 1 {
            let (x, y) = ip[ip.len() - 1];
            px.push((y, x));
        }
    }
    px.sort_unstable();
    px.dedup();
    // runs of pixels in a row, each an s x s block
    let mut spans = Vec::new();
    let mut i = 0;
    while i < px.len() {
        let (y, x) = px[i];
        let mut j = i + 1;
        while j < px.len() && px[j] == (y, px[j - 1].1 + 1) {
            j += 1;
        }
        let (xa, xb) = ((x * scale).max(0), ((px[j - 1].1 + 1) * scale).min(pw));
        if xa < xb {
            for r in (y * scale).max(0)..((y + 1) * scale).min(ph) {
                spans.push((r, xa, xb));
            }
        }
        i = j;
    }
    spans
}

/// The pixels whose centres are inside the ellipse in the box (x, y, w,
/// h), device pixels, as spans, rows 0..ph. In integers, doubled (a
/// pixel's centre is 2p+1): the board has no FPU, floats are library calls.
fn ellipse_spans(x: i64, y: i64, w: i64, h: i64, ph: i32, out: &mut Vec<(i32, i32, i32)>) {
    if w <= 0 || h <= 0 {
        return;
    }
    let (cx, cy, rx, ry) = (2 * x + w, 2 * y + h, w, h);
    let (rx2, ry2) = (rx * rx, ry * ry);
    for py in y.max(0)..(y + h).min(ph as i64) {
        let dy = 2 * py + 1 - cy;
        if dy.abs() >= ry {
            continue;
        }
        // the widest d with d^2 ry^2 < rx^2 (ry^2 - dy^2)
        let q = rx2 * (ry2 - dy * dy);
        let mut d = (((q - 1) / ry2) as u64).isqrt() as i64;
        while (d + 1) * (d + 1) * ry2 < q {
            d += 1;
        }
        // centres 2p+1 in [cx-d, cx+d]
        let xa = (cx - d - 1 + 1).div_euclid(2);
        let xb = (cx + d - 1).div_euclid(2) + 1;
        if xa < xb {
            out.push((py as i32, xa as i32, xb as i32));
        }
    }
}

fn copy_rows(src: &PixRef, dst: &PixRef, r: [i32; 4], (ox, oy): (i32, i32)) {
    let [x0, y0, x1, y1] = r;
    let same = Rc::ptr_eq(src, dst);
    let (dpw, dph) = {
        let d = dst.borrow();
        (d.pw, d.ph)
    };
    // clip to the destination, in source coordinates
    let (x0, x1) = (x0.max(-ox), x1.min(dpw - ox));
    let (y0, y1) = (y0.max(-oy), y1.min(dph - oy));
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let n = (x1 - x0) as usize;
    if same {
        let mut p = dst.borrow_mut();
        let pw = p.pw;
        let mut row = |y: i32| {
            let s = (y * pw + x0) as usize;
            let d = ((y + oy) * pw + x0 + ox) as usize;
            p.d.copy_within(s..s + n, d);
        };
        // moving down, the rows below are written first, before they are read
        if oy > 0 {
            (y0..y1).rev().for_each(&mut row);
        } else {
            (y0..y1).for_each(&mut row);
        }
    } else {
        let s = src.borrow();
        let mut d = dst.borrow_mut();
        let (spw, dpw) = (s.pw, d.pw);
        for y in y0..y1 {
            let a = (y * spw + x0) as usize;
            let b = ((y + oy) * dpw + x0 + ox) as usize;
            d.d.copy_from(b, &s.d, a, n);
        }
    }
}

/// Split a path into dashes: lengths from `dash` (on, off, on, ...),
/// starting `offset` into the pattern. Returns the pieces in order, the
/// even ones on, the odd ones off.
fn dash_pieces(pts: &[P], dash: &[f64], offset: f64) -> Vec<Vec<P>> {
    let total: f64 = dash.iter().sum();
    if total <= 0.0 || pts.len() < 2 {
        return vec![pts.to_vec()];
    }
    let mut out: Vec<Vec<P>> = Vec::new();
    // where in the pattern we start
    let mut k = 0;
    let mut left = dash[0];
    let mut o = offset % total;
    while o > 0.0 {
        if o >= left {
            o -= left;
            k = (k + 1) % dash.len();
            left = dash[k];
        } else {
            left -= o;
            o = 0.0;
        }
    }
    let mut cur = vec![pts[0]];
    // keep the pieces' parity matching the dash index
    let mut pieces_k: Vec<usize> = Vec::new();
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let mut t = 0.0;
        while len - t > left {
            t += left;
            let p = (a.0 + (b.0 - a.0) * t / len, a.1 + (b.1 - a.1) * t / len);
            cur.push(p);
            out.push(std::mem::replace(&mut cur, vec![p]));
            pieces_k.push(k);
            k = (k + 1) % dash.len();
            left = dash[k];
        }
        left -= len - t;
        cur.push(b);
    }
    out.push(cur);
    pieces_k.push(k);
    // re-index so that on pieces are even: pad with empty pieces
    let mut res = Vec::new();
    for (piece, kk) in out.into_iter().zip(pieces_k) {
        if (res.len() % 2) != (kk % 2) {
            res.push(Vec::new());
        }
        res.push(piece);
    }
    res
}

#[cfg(test)]
mod ellipse_tests {
    /// The integer spans have the pixels whose centres a float test puts
    /// inside, give or take one at a span's end (a centre on the edge).
    #[test]
    fn spans_match_float() {
        for (x, y, w, h) in [
            (10, 20, 9, 9),
            (0, 0, 1, 1),
            (-5, 3, 40, 17),
            (100, 50, 230, 170),
            (3, 4, 2, 30),
        ] {
            let mut v = Vec::new();
            super::ellipse_spans(x, y, w, h, 480, &mut v);
            let (cx, cy, rx, ry) = (
                x as f64 + w as f64 / 2.0,
                y as f64 + h as f64 / 2.0,
                w as f64 / 2.0,
                h as f64 / 2.0,
            );
            for py in y.max(0)..y + h {
                let yc = py as f64 + 0.5;
                let inside: Vec<i64> = (x - 1..x + w + 1)
                    .filter(|&px| {
                        let (dx, dy) = ((px as f64 + 0.5 - cx) / rx, (yc - cy) / ry);
                        dx * dx + dy * dy < 1.0
                    })
                    .collect();
                let got = v.iter().find(|s| s.0 as i64 == py);
                match (inside.first(), got) {
                    (None, None) => {}
                    (Some(&a), Some(&(_, xa, xb))) => {
                        let b = *inside.last().unwrap() + 1;
                        assert!(
                            (xa as i64 - a).abs() <= 1 && (xb as i64 - b).abs() <= 1,
                            "box {x},{y} {w}x{h} row {py}: {xa}..{xb} vs {a}..{b}"
                        );
                    }
                    (a, g) => assert!(
                        inside.len() <= 1,
                        "box {x},{y} {w}x{h} row {py}: {g:?} vs {a:?}"
                    ),
                }
            }
        }
    }
}
