//! menu.rs - the top menu bar, its pull-down menus (F9), and the function
//! key bar at the bottom of the screen.
//!
//! Menus are static tables. Choosing an item yields its command number;
//! the application decides what that command does.
//!
//! Geometry follows mc: titles start at column 2 with three spaces between
//! " Title " cells; a pull-down opens one column left of its title with
//! labels in one column and shortcuts aligned in another.

use crate::keys::*;
use crate::screen::*;
use crate::skin::*;
use crate::util::{utf8_len, utf8_next};

pub struct MenuItem {
    pub label: &'static str, // '&' marks the hotkey; "" = separator
    pub keys: &'static str,  // shortcut shown on the right, or ""
    pub cmd: i32,
}

pub struct Menu {
    pub title: &'static str, // '&' marks the hotkey
    pub items: &'static [MenuItem],
}

fn text_len(s: &str) -> i32 {
    utf8_len(s.as_bytes()) - if s.contains('&') { 1 } else { 0 }
}

/// Column where the " Title " cell of menu i starts.
fn title_x(m: &[Menu], i: usize) -> i32 {
    let mut x = 1;
    for j in 0..i {
        x += text_len(m[j].title) + 2 + 3;
    }
    x
}

/// Draw `s`, showing the letter after '&' in `hot`.
fn put_hot(ui: &mut Ui, y: i32, x: i32, s: &str, attr: i32, hot: i32) -> i32 {
    let s = s.as_bytes();
    let mut x = x;
    let mut next_hot = false;
    let mut i = 0;
    while i < s.len() {
        let c = utf8_next(s, &mut i);
        if c == '&' as u32 {
            next_hot = true;
            continue;
        }
        ui.put(y, x, c, if next_hot { hot } else { attr });
        x += 1;
        next_hot = false;
    }
    x
}

/// Draw the bar on row 0. `open` is the index of the pulled-down menu
/// (highlighted), or -1 for the idle black-on-cyan bar.
pub fn menubar_draw(ui: &mut Ui, menus: &[Menu], open: i32) {
    if open < 0 {
        let cols = ui.cols;
        ui.fill(0, 0, 1, cols, ' ' as u32, A_MENUBAR);
        for i in 0..menus.len() {
            put_hot(ui, 0, title_x(menus, i) + 1, menus[i].title, A_MENUBAR, A_MENUBAR);
        }
        return;
    }
    let cols = ui.cols;
    ui.fill(0, 0, 1, cols, ' ' as u32, A_MENU);
    for i in 0..menus.len() {
        let sel = i as i32 == open;
        let x = title_x(menus, i);
        let a = if sel { A_MENU_SEL } else { A_MENU };
        let h = if sel { A_MENU_HOTSEL } else { A_MENU_HOT };
        ui.put(0, x, ' ' as u32, a);
        let x = put_hot(ui, 0, x + 1, menus[i].title, a, h);
        ui.put(0, x, ' ' as u32, a);
    }
}

/// The " 1Help  2Menu ..." bar on row y; labels[i] is for F(i+1).
pub fn keybar_draw(ui: &mut Ui, y: i32, labels: &[&str]) {
    let slot = ui.cols / 10;
    let mut x = 0;
    for i in 0..10 {
        let w = if i == 9 { ui.cols - x } else { slot };
        let num = format!("{:>2}", i + 1);
        ui.text(y, x, 2, num.as_bytes(), A_KEY_NUM, T_LEFT);
        ui.text(y, x + 2, w - 2, labels[i as usize].as_bytes(), A_KEY_LABEL, T_LEFT);
        x += w;
    }
}

/// Which F key (1..10) the key bar shows at column x.
pub fn keybar_hit(ui: &Ui, x: i32) -> i32 {
    let slot = x / if ui.cols / 10 > 0 { ui.cols / 10 } else { 1 };
    if slot > 9 {
        10
    } else {
        slot + 1
    }
}

/// Index of the menu whose title is at screen column x on row 0, or -1.
pub fn menubar_hit(menus: &[Menu], x: i32) -> i32 {
    for i in 0..menus.len() {
        let tx = title_x(menus, i);
        if x >= tx && x < tx + text_len(menus[i].title) + 2 {
            return i as i32;
        }
    }
    -1
}

/// Pull-down geometry: box x, width, height and the shortcut column.
fn pulldown_geometry(ui: &Ui, menus: &[Menu], which: usize) -> (i32, i32, i32, i32) {
    let m = &menus[which];
    let mut label_w = 0;
    let mut keys_w = 0;
    for it in m.items.iter() {
        if it.label.is_empty() {
            continue;
        }
        if text_len(it.label) > label_w {
            label_w = text_len(it.label);
        }
        if utf8_len(it.keys.as_bytes()) > keys_w {
            keys_w = utf8_len(it.keys.as_bytes());
        }
    }
    let inner = 1 + label_w + if keys_w > 0 { 2 + keys_w } else { 1 };
    let w = inner + 2;
    let h = m.items.len() as i32 + 2;
    let mut x = title_x(menus, which) - 1;
    if x + w > ui.cols {
        x = ui.cols - w;
    }
    if x < 0 {
        x = 0;
    }
    (x, w, h, x + 1 + 1 + label_w + 2)
}

fn pulldown_draw(ui: &mut Ui, menus: &[Menu], which: usize, sel: i32) {
    let m = &menus[which];
    let (gx, gw, gh, keys_x) = pulldown_geometry(ui, menus, which);
    ui.fill(1, gx, gh, gw, ' ' as u32, A_MENU);
    ui.draw_box(1, gx, gh, gw, A_MENU);
    for (i, it) in m.items.iter().enumerate() {
        let y = 2 + i as i32;
        let s = i as i32 == sel;
        let a = if s { A_MENU_SEL } else { A_MENU };
        let h = if s { A_MENU_HOTSEL } else { A_MENU_HOT };
        if it.label.is_empty() {
            ui.put(y, gx, BOX_LT, A_MENU);
            ui.hline(y, gx + 1, gw - 2, BOX_H, A_MENU);
            ui.put(y, gx + gw - 1, BOX_RT, A_MENU);
            continue;
        }
        ui.fill(y, gx + 1, 1, gw - 2, ' ' as u32, a);
        put_hot(ui, y, gx + 2, it.label, a, h);
        if !it.keys.is_empty() {
            ui.puts(y, keys_x, it.keys.as_bytes(), a);
        }
    }
    ui.shadow(1, gx, gh, gw);
}

/// Next selectable item from `i` in direction `dir` (wrapping).
fn step(m: &Menu, i: i32, dir: i32) -> i32 {
    let n = m.items.len() as i32;
    let mut i = i;
    for _ in 0..n {
        i = (i + dir + n) % n;
        if !m.items[i as usize].label.is_empty() {
            return i;
        }
    }
    0
}

fn item_for_hotkey(m: &Menu, k: i32) -> i32 {
    for (i, it) in m.items.iter().enumerate() {
        let l = it.label.as_bytes();
        if let Some(a) = l.iter().position(|&c| c == b'&') {
            if a + 1 < l.len() && (l[a + 1] as i32 | 0x20) == (k | 0x20) {
                return i as i32;
            }
        }
    }
    -1
}

/// Run the menus modally, starting with menu `which` pulled down. Returns
/// the chosen command (0 if cancelled) and the menu it came from, so
/// "Left" and "Right" can act on their own panel.
pub fn menu_run(ui: &mut Ui, menus: &[Menu], which: usize) -> (i32, usize) {
    let n = menus.len();
    let mut m = which;
    let mut sel = step(&menus[m], -1, 1);
    ui.begin_modal();
    let r = loop {
        ui.dlg_paint(); // main screen underneath
        menubar_draw(ui, menus, m as i32);
        pulldown_draw(ui, menus, m, sel);
        ui.cursor(-1, 0);
        ui.flush();

        let k = ui.key_get(-1);
        if k == K_RESIZE {
            ui.update_size();
        } else if k == K_QUIT || k == K_ESC || k == k_f(9) || k == k_f(10) || k == k_ctrl(b'c') || k == k_ctrl(b'g') {
            break 0;
        } else if k == K_LEFT {
            m = (m + n - 1) % n;
            sel = step(&menus[m], -1, 1);
        } else if k == K_RIGHT {
            m = (m + 1) % n;
            sel = step(&menus[m], -1, 1);
        } else if k == K_UP {
            sel = step(&menus[m], sel, -1);
        } else if k == K_DOWN {
            sel = step(&menus[m], sel, 1);
        } else if k == K_HOME || k == K_PGUP {
            sel = step(&menus[m], -1, 1);
        } else if k == K_END || k == K_PGDN {
            sel = step(&menus[m], menus[m].items.len() as i32, -1);
        } else if k == K_ENTER {
            break menus[m].items[sel as usize].cmd;
        } else if k == K_MOUSE {
            let ms = ui.mouse;
            if ms.release || ms.button != 0 {
                continue;
            }
            if ms.y == 0 {
                let i = menubar_hit(menus, ms.x);
                if i < 0 {
                    break 0;
                }
                m = i as usize;
                sel = step(&menus[m], -1, 1);
                continue;
            }
            let (gx, gw, _, _) = pulldown_geometry(ui, menus, m);
            let i = ms.y - 2;
            if ms.x > gx && ms.x < gx + gw - 1 && i >= 0 && i < menus[m].items.len() as i32 {
                if menus[m].items[i as usize].label.is_empty() {
                    continue;
                }
                break menus[m].items[i as usize].cmd;
            }
            break 0; // click outside closes the menu
        } else if k > 0 && k < 256 {
            let i = item_for_hotkey(&menus[m], k);
            if i >= 0 {
                break menus[m].items[i as usize].cmd;
            }
        }
    };
    ui.end_modal();
    (r, m)
}
