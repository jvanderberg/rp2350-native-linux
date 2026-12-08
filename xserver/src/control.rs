// SPDX-License-Identifier: MIT
//! A line-oriented control language on stdin, for tests and scripts:
//!
//!   list                      the top-level windows
//!   dump DIR                  each shown top level as DIR/<id>.png (device pixels)
//!   move X Y                  the pointer to (X, Y) on the root
//!   down B | up B | click B   a mouse button
//!   key [ctrl+][shift+][alt+]NAME   press and release a key (a, Return, F1 ...)
//!   type TEXT                 type the text
//!   focus ID                  give a top level the keyboard
//!   mods [shift] [ctrl] [alt]  modifiers held for what follows (none: let go)
//!   mem                       the heap in use, and its peak
//!   quit

use crate::keymap;
use crate::proto::*;
use crate::server::Server;
use std::io::Write;

fn keysym(name: &str) -> Option<u32> {
    let named = [
        ("return", 0xff0d),
        ("enter", 0xff0d),
        ("backspace", 0xff08),
        ("tab", 0xff09),
        ("escape", 0xff1b),
        ("space", 0x20),
        ("up", 0xff52),
        ("down", 0xff54),
        ("left", 0xff51),
        ("right", 0xff53),
        ("home", 0xff50),
        ("end", 0xff57),
        ("pageup", 0xff55),
        ("pagedown", 0xff56),
        ("insert", 0xff63),
        ("delete", 0xffff),
    ];
    let l = name.to_ascii_lowercase();
    if let Some(&(_, k)) = named.iter().find(|n| n.0 == l) {
        return Some(k);
    }
    if let Some(f) = l.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()) {
        return Some(0xffbe + f - 1);
    }
    let mut c = name.chars();
    match (c.next(), c.next()) {
        (Some(ch), None) => Some(ch as u32),
        _ => None,
    }
}

fn press(srv: &mut Server, kc: u8, mods: u16) {
    srv.input_mods(mods);
    srv.input_key(kc, true);
}

fn release(srv: &mut Server, kc: u8, mods: u16) {
    srv.input_mods(mods);
    srv.input_key(kc, false);
}

fn key(srv: &mut Server, spec: &str) {
    let mut mods = 0u16;
    let mut held = Vec::new();
    let parts: Vec<&str> = spec.split('+').collect();
    let (name, mod_names) = parts.split_last().unwrap();
    for m in mod_names {
        let (bit, ev) = match m.to_ascii_lowercase().as_str() {
            "shift" => (1, 42),
            "ctrl" | "control" => (4, 29),
            "alt" | "meta" => (8, 56),
            "super" | "cmd" => (64, 125),
            _ => continue,
        };
        press(srv, ev + 8, mods);
        mods |= bit;
        held.push((ev + 8, bit));
    }
    let Some(sym) = keysym(name) else {
        eprintln!("crystalx: no key {name:?}");
        return;
    };
    let Some((kc, shift)) = keymap::for_keysym(sym) else {
        eprintln!("crystalx: no key types {name:?}");
        return;
    };
    if shift && mods & 1 == 0 {
        press(srv, 50, mods);
        mods |= 1;
        held.push((50, 1));
    }
    press(srv, kc, mods);
    release(srv, kc, mods);
    for (k, bit) in held.into_iter().rev() {
        release(srv, k, mods);
        mods &= !bit;
    }
    srv.input_mods(0);
}

/// The pointer to (x, y) on the screen: motion in the top-most shown top
/// level under it.
pub fn pointer_to(srv: &mut Server, x: f64, y: f64) {
    let mut hit = 0;
    for &t in &srv.wins[&ROOT].children {
        let w = &srv.wins[&t];
        if w.mapped
            && x >= w.x as f64
            && y >= w.y as f64
            && x < (w.x + w.w) as f64
            && y < (w.y + w.h) as f64
        {
            hit = t;
        }
    }
    srv.input.ptr = (x, y);
    if hit == 0 {
        srv.input_motion(0, 0.0, 0.0);
    } else {
        let w = &srv.wins[&hit];
        let (lx, ly) = (x - w.x as f64, y - w.y as f64);
        srv.input_motion(hit, lx, ly);
    }
}

pub fn run(srv: &mut Server, line: &str) -> bool {
    let mut it = line.splitn(2, ' ');
    let cmd = it.next().unwrap_or("");
    let rest = it.next().unwrap_or("").trim();
    let nums: Vec<f64> = rest
        .split_whitespace()
        .filter_map(|x| x.parse().ok())
        .collect();
    match cmd {
        "" => {}
        "quit" => return false,
        "mem" => {
            let (now, peak) = crate::mem::usage();
            println!("heap {} KiB, peak {} KiB", now / 1024, peak / 1024);
            // the biggest parts: pixels, and what clients have queued
            let kib = |b: usize| b.div_ceil(1024);
            let pm: usize = srv.pixmaps.values().map(|p| p.borrow().d.bytes()).sum();
            let (mut wn, mut wb) = (0, 0);
            for w in srv.wins.values() {
                if let Some(p) = &w.pix {
                    let b = p.borrow().d.bytes();
                    if b > 0 {
                        wn += 1;
                        wb += b;
                    }
                }
            }
            let cb: usize = srv
                .clients
                .values()
                .map(|c| c.out.capacity() + c.inbuf.capacity())
                .sum();
            println!(
                "screen {} KiB, {} pixmaps {} KiB, {} windows with pixels {} KiB, client buffers {} KiB",
                kib(srv.screen.borrow().d.bytes()),
                srv.pixmaps.len(),
                kib(pm),
                wn,
                kib(wb),
                kib(cb)
            );
        }
        "list" => {
            let tops: Vec<u32> = srv.wins[&ROOT].children.clone();
            for t in tops {
                if t == SERVER_WIN {
                    continue;
                }
                let w = &srv.wins[&t];
                println!(
                    "{:#x} {}x{}+{}+{} {} {:?}",
                    t,
                    w.w,
                    w.h,
                    w.x,
                    w.y,
                    if w.mapped { "mapped" } else { "unmapped" },
                    srv.title(t)
                );
            }
        }
        "dump" => {
            let dir = if rest.is_empty() { "." } else { rest };
            let _ = std::fs::create_dir_all(dir);
            // the screen, then each shown top level; a row at a time (the
            // board's process has 4 MiB in all)
            let save = |path: String, w: i32, h: i32, row: &mut dyn FnMut(u32, &mut [u32])| {
                let saved = std::fs::File::create(&path).and_then(|f| {
                    let mut f = std::io::BufWriter::new(f);
                    crate::png::write(&mut f, w as u32, h as u32, row)?;
                    f.flush()
                });
                match saved {
                    Ok(()) => println!("{path}"),
                    Err(e) => eprintln!("crystalx: {path}: {e}"),
                }
            };
            let (sw, sh) = (srv.screen_w, srv.screen_h);
            save(format!("{dir}/screen.png"), sw, sh, &mut |y, buf| {
                crate::screen::rows(srv, y as i32, buf)
            });
            let tops: Vec<u32> = srv.wins[&ROOT].children.clone();
            for t in tops {
                if !srv.viewable(t) || t == SERVER_WIN {
                    continue;
                }
                let (Some((w, h)), Some((src, ax, ay))) = (srv.top_size(t), srv.win_source(t))
                else {
                    continue;
                };
                let vis = crate::visual::get();
                save(format!("{dir}/{t:x}.png"), w, h, &mut |y, buf| {
                    let p = src.borrow();
                    p.d.read_to(
                        ((y as i32 + ay) * p.pw + ax) as usize,
                        &mut buf[..w as usize],
                    );
                    if vis.indexed() {
                        buf.iter_mut().for_each(|v| *v = vis.rgb(*v));
                    }
                });
            }
        }
        "move" if nums.len() == 2 => pointer_to(srv, nums[0], nums[1]),
        "down" | "up" | "click" if nums.len() == 1 => {
            let b = nums[0] as u8;
            let top = srv.input.ptr_top;
            if cmd != "up" {
                srv.input_button(top, b, true);
            }
            if cmd != "down" {
                srv.input_button(top, b, false);
            }
        }
        "key" => key(srv, rest),
        "type" => {
            for ch in rest.chars() {
                let k = if ch == ' ' {
                    "space".to_string()
                } else {
                    ch.to_string()
                };
                key(srv, &k);
            }
        }
        "mods" => {
            let mut m = 0;
            for w in rest.split_whitespace() {
                m |= match w {
                    "shift" => 1,
                    "ctrl" => 4,
                    "alt" => 8,
                    "super" => 64,
                    _ => 0,
                };
            }
            srv.input_mods(m);
        }
        "focus" => {
            if let Ok(id) = u32::from_str_radix(rest.trim_start_matches("0x"), 16) {
                srv.input_focus(id, true);
            }
        }
        _ => eprintln!("crystalx: unknown command {line:?}"),
    }
    true
}
