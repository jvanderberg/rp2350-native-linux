// SPDX-License-Identifier: MIT
//! Windows draw on the screen. There is one picture, `Server::screen` (on
//! the glass display, the framebuffer core 1 isn't showing), and a window
//! that can be seen draws straight into it, clipped to what of it can be
//! seen. No copy of a window is made to show it.
//!
//! - **What can be seen** of each window (`Shown`, kept in
//!   `Server::shown`): its inside less what covers it (windows above it, and
//!   above its ancestors, and its own children), and its border's part.
//! - **What can't** (a dialog over it, its console not on view, unmapped)
//!   is kept in the window's own pixels, `Win::pix`, which are right only
//!   there: a drawing request paints the screen where the window can be
//!   seen and its pixels where it can't (`paint_win`). A window all on view
//!   costs nothing more than the screen: its pixels are then `dormant`, a
//!   size with no buffer, which is made when part of it can't be seen.
//! - **When that changes** (`refresh`, after any request that maps, moves,
//!   stacks or resizes windows): what each window can no longer be seen in
//!   is copied from the screen to its pixels, then what it can now be seen
//!   in from its pixels to the screen, and the borders and the root's
//!   black where they now show. So programs never have to draw again
//!   because a window was uncovered.

use crate::proto::ROOT;
use crate::raster::{Paint, PixRef};
use crate::region::{self, R};
use crate::server::Server;
use crate::window::Bg;
use std::collections::HashMap;
use std::rc::Rc;

/// What of a window can be seen (device pixels).
#[derive(Clone, PartialEq)]
pub struct Shown {
    /// Where its inside's top left is on the screen.
    pub at: (i32, i32),
    /// Its inside's size.
    pub size: (i32, i32),
    /// Its inside that can be seen, on the screen.
    pub vis: Rc<Vec<R>>,
    /// Its border that can be seen, on the screen.
    pub border: Rc<Vec<R>>,
    /// Its inside that can't, in its own pixels' coordinates.
    pub hidden: Rc<Vec<R>>,
}

impl Server {
    /// Where win's inside starts on the screen, in X pixels.
    fn inside_at(&self, win: u32) -> (i32, i32) {
        if win == ROOT {
            return (0, 0);
        }
        let Some(w) = self.wins.get(&win) else {
            return (0, 0);
        };
        let (px, py) = self.inside_at(w.parent);
        (px + w.x + w.bw, py + w.y + w.bw)
    }

    /// What every window can be seen in now (none while the screen isn't
    /// the server's).
    fn layout(&self) -> HashMap<u32, Shown> {
        let mut out = HashMap::new();
        if self.screen_on {
            let s = self.scale;
            self.walk(
                ROOT,
                [0, 0, self.screen_w * s, self.screen_h * s],
                &[],
                &mut out,
            );
        }
        out
    }

    /// win and what's inside it, if it is mapped: `clip` its parent's
    /// inside, `covers` the windows above it and above its ancestors.
    fn walk(&self, win: u32, clip: R, covers: &[R], out: &mut HashMap<u32, Shown>) {
        let Some(w) = self.wins.get(&win) else { return };
        if !w.mapped || w.input_only {
            return;
        }
        let s = self.scale;
        let (ix, iy) = self.inside_at(win);
        let (ix, iy, bw) = (ix * s, iy * s, w.bw * s);
        let inner = [ix, iy, ix + w.w * s, iy + w.h * s];
        let outer = [ix - bw, iy - bw, inner[2] + bw, inner[3] + bw];
        let seen = region::minus(&[region::isect(outer, clip)], covers);
        let border = region::minus(&seen, &[inner]);
        // the children that cover it: mapped, not input only, bottom to top
        let kids: Vec<(u32, R)> = w
            .children
            .iter()
            .filter_map(|&c| {
                let k = self.wins.get(&c)?;
                if !k.mapped || k.input_only {
                    return None;
                }
                let (kx, ky, kb) = (ix + k.x * s, iy + k.y * s, k.bw * s);
                Some((c, [kx, ky, kx + k.w * s + 2 * kb, ky + k.h * s + 2 * kb]))
            })
            .collect();
        let outers: Vec<R> = kids.iter().map(|k| k.1).collect();
        let vis = region::minus(&region::clip(&seen, inner), &outers);
        let hidden = region::minus(&[[0, 0, w.w * s, w.h * s]], &region::shift(&vis, -ix, -iy));
        out.insert(
            win,
            Shown {
                at: (ix, iy),
                size: (w.w * s, w.h * s),
                vis: Rc::new(vis),
                border: Rc::new(border),
                hidden: Rc::new(hidden),
            },
        );
        let inner_clip = region::isect(inner, clip);
        for (i, &(c, _)) in kids.iter().enumerate() {
            let mut cv = covers.to_vec();
            cv.extend(kids[i + 1..].iter().map(|k| k.1));
            self.walk(c, inner_clip, &cv, out);
        }
    }

    /// The screen made what the windows now say: what each window can no
    /// longer be seen in saved to its pixels, then what it now can be shown
    /// from them, with the borders and the root.
    pub fn refresh(&mut self) {
        self.layout_dirty = false;
        let new = self.layout();
        if new == self.shown {
            return;
        }
        let old = std::mem::take(&mut self.shown);
        let same = |a: &Shown, b: &Shown| a.at == b.at && a.size == b.size;
        // first every save, before anything on the screen changes
        for (&win, o) in &old {
            let lost = match new.get(&win) {
                Some(n) if same(o, n) => region::minus(&o.vis, &n.vis),
                _ => o.vis.to_vec(),
            };
            if !lost.is_empty() {
                self.save(win, o, &lost);
            }
        }
        let mut changed = Vec::new();
        for (&win, n) in &new {
            let (gained, border) = match old.get(&win) {
                Some(o) if same(o, n) => (
                    region::minus(&n.vis, &o.vis),
                    region::minus(&n.border, &o.border),
                ),
                _ => (n.vis.to_vec(), n.border.to_vec()),
            };
            if !gained.is_empty() {
                self.restore(win, n, &gained);
                changed.extend_from_slice(&gained);
            }
            if !border.is_empty() {
                self.paint_border(win, n, &border);
                changed.extend(border);
            }
        }
        // a window all on view keeps no copy of its pixels: the screen has
        // them (a copy is made again when part of it is covered)
        for (&win, n) in &new {
            if n.hidden.is_empty() && win != ROOT {
                if let Some(p) = self.wins.get(&win).and_then(|w| w.pix.as_ref()) {
                    p.borrow_mut().sleep();
                }
            }
        }
        self.shown = new;
        self.note_rows(&changed);
    }

    /// win's pixels, with a buffer: for what of it can't be seen. A dormant
    /// window's pixels were its background (as `restore` shows them), so
    /// the new buffer starts as that.
    fn awake_pix(&self, win: u32) -> Option<PixRef> {
        let pix = self.wins.get(&win)?.pix.clone()?;
        let mut p = pix.borrow_mut();
        if !p.awake() {
            p.wake();
            if let Some(src) = self.bg_src(win) {
                let spans: Vec<(i32, i32, i32)> = (0..p.ph).map(|y| (y, 0, p.pw)).collect();
                Paint {
                    func: 3,
                    pm: !0,
                    src,
                    clip: Default::default(),
                }
                .spans(&mut p, &spans);
            }
        }
        drop(p);
        Some(pix)
    }

    /// Screen rects (`lost`, win's) to its pixels; `at` where it was.
    fn save(&self, win: u32, at: &Shown, lost: &[R]) {
        let Some(pix) = self.wins.get(&win).and_then(|w| w.pix.clone()) else {
            return;
        };
        let scr = self.screen.borrow();
        let mut p = pix.borrow_mut();
        if (p.pw, p.ph) != at.size {
            return; // resized since: its pixels were made right then (`pull`)
        }
        p.wake();
        let (ax, ay) = at.at;
        let ppw = p.pw;
        for r in lost {
            let n = (r[2] - r[0]) as usize;
            for y in r[1]..r[3] {
                p.d.copy_from(
                    ((y - ay) * ppw + r[0] - ax) as usize,
                    &scr.d,
                    (y * scr.pw + r[0]) as usize,
                    n,
                );
            }
        }
    }

    /// Screen rects (`gained`, win's) from its pixels, or the root's black.
    fn restore(&self, win: u32, at: &Shown, gained: &[R]) {
        let mut scr = self.screen.borrow_mut();
        let pix = self.wins.get(&win).and_then(|w| w.pix.clone());
        let Some(pix) = pix.filter(|_| win != ROOT) else {
            let black = crate::visual::get().black();
            for r in gained {
                scr.fill_rect_raw(r[0], r[1], r[2], r[3], black);
            }
            return;
        };
        // dormant: nothing drawn in it off the screen, so its background
        if !pix.borrow().awake() {
            let src = self
                .bg_src(win)
                .unwrap_or(crate::raster::Src::Solid(crate::visual::get().black()));
            let paint = Paint {
                func: 3,
                pm: !0,
                src,
                clip: Default::default(),
            }
            .shifted(at.at.0, at.at.1)
            .clipped(gained);
            let (y0, y1) = region::rows(gained);
            let (x0, x1) = gained
                .iter()
                .fold((i32::MAX, i32::MIN), |(a, b), r| (a.min(r[0]), b.max(r[2])));
            let spans: Vec<(i32, i32, i32)> = (y0..y1).map(|y| (y, x0, x1)).collect();
            paint.spans(&mut scr, &spans);
            return;
        };
        let p = pix.borrow();
        let (ax, ay) = at.at;
        let spw = scr.pw;
        for r in gained {
            let n = (r[2] - r[0]) as usize;
            for y in r[1]..r[3] {
                scr.d.copy_from(
                    (y * spw + r[0]) as usize,
                    &p.d,
                    ((y - ay) * p.pw + r[0] - ax) as usize,
                    n,
                );
            }
        }
    }

    /// win's border where `rs` are, as its attributes say (a pixmap's
    /// origin at the inside's top left).
    fn paint_border(&self, win: u32, at: &Shown, rs: &[R]) {
        let Some(w) = self.wins.get(&win) else { return };
        let src = match &w.border {
            Bg::Pixel(v) => crate::raster::Src::Solid(*v),
            Bg::Pixmap(t) => crate::raster::Src::Tile {
                p: t.clone(),
                ox: at.at.0,
                oy: at.at.1,
            },
            _ => return,
        };
        let paint = Paint {
            func: 3,
            pm: !0,
            src,
            clip: Default::default(),
        }
        .clipped(rs);
        let (y0, y1) = region::rows(rs);
        let (x0, x1) = rs
            .iter()
            .fold((i32::MAX, i32::MIN), |(a, b), r| (a.min(r[0]), b.max(r[2])));
        let spans: Vec<(i32, i32, i32)> = (y0..y1).map(|y| (y, x0, x1)).collect();
        paint.spans(&mut self.screen.borrow_mut(), &spans);
    }

    /// Rows of the screen drawn in (for the glass display to show).
    fn note_rows(&mut self, rs: &[R]) {
        let (a, b) = region::rows(rs);
        if a < b {
            self.dirty_rows.push((a, b));
        }
    }

    /// Paint on win (its device pixels): the screen where it can be seen,
    /// its pixels where it can't.
    pub fn paint_win(&mut self, win: u32, paint: Paint, what: Marks) {
        let Some(sh) = self.shown.get(&win).cloned() else {
            if let Some(pix) = self.awake_pix(win) {
                what.paint(paint, &pix, 0, 0);
            }
            return;
        };
        if !sh.hidden.is_empty() {
            if let Some(pix) = self.awake_pix(win) {
                what.paint(paint.clone().clipped(&sh.hidden), &pix, 0, 0);
            }
        }
        if sh.vis.is_empty() {
            return;
        }
        let (dx, dy) = sh.at;
        let screen = self.screen.clone();
        what.paint(paint.shifted(dx, dy).clipped(&sh.vis), &screen, dx, dy);
        let (a, b) = region::rows(&sh.vis);
        let (sa, sb) = what.rows();
        let (a, b) = (a.max(sa + dy), b.min(sb + dy));
        if a < b {
            self.dirty_rows.push((a, b));
        }
    }

    /// win's pixels made right everywhere (the screen's part of them
    /// copied in), for reading them, or before they change size.
    pub fn pull(&mut self, win: u32) {
        if let Some(sh) = self.shown.get(&win).cloned() {
            self.save(win, &sh, &sh.vis);
        }
    }

    /// Where win's pixels can be read: the screen and where its (0, 0) is
    /// there when all of it can be seen, else its own (made right).
    pub fn win_source(&mut self, win: u32) -> Option<(PixRef, i32, i32)> {
        if let Some(sh) = self.shown.get(&win) {
            if sh.hidden.is_empty() {
                return Some((self.screen.clone(), sh.at.0, sh.at.1));
            }
        }
        self.pull(win);
        Some((self.awake_pix(win)?, 0, 0))
    }

    /// Where on win a plain copy lands: the screen (with win's (0, 0)
    /// there) and the rects it may write there, and its pixels and theirs
    /// (None: anywhere).
    pub fn win_dests(&self, win: u32) -> Vec<(PixRef, i32, i32, Option<Vec<R>>)> {
        let mut out = Vec::new();
        match self.shown.get(&win) {
            None => out.extend(self.awake_pix(win).map(|p| (p, 0, 0, None))),
            Some(sh) => {
                if !sh.hidden.is_empty() {
                    let pix = self.awake_pix(win);
                    out.extend(pix.map(|p| (p, 0, 0, Some(sh.hidden.to_vec()))));
                }
                if !sh.vis.is_empty() {
                    out.push((self.screen.clone(), sh.at.0, sh.at.1, Some(sh.vis.to_vec())));
                }
            }
        }
        out
    }

    /// The screen's rows y0.. (as many as `out` holds whole rows of), as
    /// the screen has them (palette entries at depths 2 and 4).
    pub fn screen_rows(&self, y0: i32, out: &mut [u32]) {
        let scr = self.screen.borrow();
        let n = (out.len() / scr.pw as usize).min((scr.ph - y0).max(0) as usize);
        for r in 0..n {
            let at = (y0 as usize + r) * scr.pw as usize;
            scr.d
                .read_to(at, &mut out[r * scr.pw as usize..(r + 1) * scr.pw as usize]);
        }
    }
}

/// What a paint covers: spans (row, x0, x1), or coverage (bx, by, bw, bh,
/// a byte a pixel), in the drawable's device pixels.
pub enum Marks<'a> {
    Spans(&'a [(i32, i32, i32)]),
    Cover(i32, i32, i32, i32, &'a [u8]),
}

impl Marks<'_> {
    /// paint them on dst, whose (0, 0) is (dx, dy) of the drawable's.
    fn paint(&self, mut paint: Paint, dst: &PixRef, dx: i32, dy: i32) {
        paint.untangle(dst);
        let mut d = dst.borrow_mut();
        match *self {
            Marks::Spans(sp) if dx == 0 && dy == 0 => paint.spans(&mut d, sp),
            Marks::Spans(sp) => {
                let moved: Vec<(i32, i32, i32)> = sp
                    .iter()
                    .map(|&(y, a, b)| (y + dy, a + dx, b + dx))
                    .collect();
                paint.spans(&mut d, &moved);
            }
            Marks::Cover(bx, by, bw, bh, c) => paint.coverage(&mut d, bx + dx, by + dy, bw, bh, c),
        }
    }

    /// The rows they're in, y0..y1.
    fn rows(&self) -> (i32, i32) {
        match *self {
            Marks::Spans(sp) => sp.iter().fold((i32::MAX, i32::MIN), |(a, b), s| {
                (a.min(s.0), b.max(s.0 + 1))
            }),
            Marks::Cover(_, by, _, bh, _) => (by, by + bh),
        }
    }
}
