// SPDX-License-Identifier: MIT
//! The screen, with one program on it at a time and no window manager:
//! what crystalX's tabs do for an X program, for the whole screen.
//!
//! - A program's main window is made the screen's size, as far as its size
//!   hints let it, and centred; it gets the keyboard.
//! - A dialog (WM_TRANSIENT_FOR) stays where the program put it if that is
//!   on the screen, else goes in the middle; it gets the keyboard while it
//!   is up.
//! - A menu or popup (override-redirect) is kept inside the screen.
//!
//! And the screen's picture: the mapped top levels over the root, bottom
//! to top, as 0xRRGGBB, a row at a time.

use crate::proto::{ROOT, SERVER_WIN};
use crate::server::{FeCmd, Server};

/// Act on what the server asked of the window system since the last call.
pub fn handle(srv: &mut Server) {
    let cmds = std::mem::take(&mut srv.fe);
    for c in cmds {
        match c {
            FeCmd::Show(top) => show(srv, top),
            FeCmd::Hide(top) | FeCmd::Destroy(top) => gone(srv, top),
            _ => {}
        }
    }
}

fn show(srv: &mut Server, top: u32) {
    let (sw, sh) = (srv.screen_w, srv.screen_h);
    let Some(w) = srv.wins.get(&top) else { return };
    let (ow, oh) = (w.w + 2 * w.bw, w.h + 2 * w.bw);
    if srv.verbose {
        eprintln!("crystalx: show {top:#x} {ow}x{oh} override {} transient {:?}", w.override_redirect, srv.transient_for(top));
    }
    if w.override_redirect {
        let nx = w.x.min(sw - ow).max(0);
        let ny = w.y.min(sh - oh).max(0);
        if (nx, ny) != (w.x, w.y) {
            srv.input_move(top, nx, ny);
        }
        return;
    }
    if srv.transient_for(top).is_some() {
        let inside = w.x >= 0 && w.y >= 0 && w.x + ow <= sw && w.y + oh <= sh;
        if !(srv.size_hints(top).placed && inside) {
            srv.input_move(top, ((sw - ow) / 2).max(0), ((sh - oh) / 2).max(0));
        }
    } else {
        let bw = w.bw;
        let (fw, fh) = srv.size_hints(top).fit(sw - 2 * bw, sh - 2 * bw);
        srv.input_resize(top, fw, fh);
        let (ow, oh) = (fw + 2 * bw, fh + 2 * bw);
        srv.input_move(top, ((sw - ow) / 2).max(0), ((sh - oh) / 2).max(0));
    }
    srv.input_raise(top);
    srv.input_focus(top, true);
}

/// A top level went away: the keyboard to the top one left.
fn gone(srv: &mut Server, top: u32) {
    if srv.input.key_top != top {
        return;
    }
    srv.input_focus(top, false);
    let next = srv.wins[&ROOT].children.iter().rev().copied().find(|&c| {
        c != top && c != SERVER_WIN && srv.wins.get(&c).is_some_and(|w| w.mapped && !w.override_redirect && !w.input_only)
    });
    if let Some(n) = next {
        srv.input_focus(n, true);
    }
}

/// Rows y0.. of the screen into out (the screen's width a row, as many
/// rows as fit), as 0xRRGGBB.
pub fn rows(srv: &Server, y0: i32, out: &mut [u32]) {
    compose(srv, y0, out, true);
}

/// As `rows`, as the drawables have them: palette entries at depths 2 and 4.
pub fn rows_raw(srv: &Server, y0: i32, out: &mut [u32]) {
    compose(srv, y0, out, false);
}

fn compose(srv: &Server, y0: i32, out: &mut [u32], rgb: bool) {
    let sw = srv.screen_w;
    let n = out.len() as i32 / sw;
    // the root: black
    out.fill(if rgb { 0 } else { crate::visual::get().black() });
    let clip = [0, 0, sw, n];
    for &c in &srv.wins[&ROOT].children {
        let Some(w) = srv.wins.get(&c) else { continue };
        if c == SERVER_WIN || !w.mapped || w.input_only {
            continue;
        }
        srv.compose(c, out, sw, w.x + w.bw, w.y + w.bw - y0, clip, rgb);
    }
}

/// The one window on rows y0..y0+n, if that is all there is there: a
/// borderless top level across the screen, at scale 1 with 4-bit packed
/// pixels, with no children shown (as the glass framebuffer can show it
/// straight).
pub fn sole_window(srv: &Server, y0: i32, n: i32) -> Option<(u32, crate::raster::PixRef)> {
    let sw = srv.screen_w;
    let mut hit = None;
    for &c in &srv.wins[&ROOT].children {
        let Some(w) = srv.wins.get(&c) else { continue };
        if c == SERVER_WIN || !w.mapped || w.input_only {
            continue;
        }
        let (x1, y1) = (w.x + w.w + 2 * w.bw, w.y + w.h + 2 * w.bw);
        if y1 <= y0 || w.y >= y0 + n || x1 <= 0 || w.x >= sw {
            continue;
        }
        if hit.is_some() {
            return None;
        }
        hit = Some((c, w));
    }
    let (id, w) = hit?;
    if w.bw != 0 || w.x != 0 || w.w != sw || w.y > y0 || w.y + w.h < y0 + n || sw % 2 != 0 {
        return None;
    }
    if w.children.iter().any(|k| srv.wins.get(k).is_some_and(|k| k.mapped && !k.input_only)) {
        return None;
    }
    let pix = w.pix.as_ref()?;
    {
        let p = pix.borrow();
        if p.s != 1 || p.pw != sw || !matches!(p.d, crate::raster::Buf::Packed { bits: 4, .. }) {
            return None;
        }
    }
    Some((id, pix.clone()))
}
