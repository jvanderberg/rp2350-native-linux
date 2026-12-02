//! mc-rs - a Midnight Commander lookalike: two panels, F-key bar, menus.
//! A port of ../../mc (C) to the Rust subset that tinyrust compiles on the board.
//!
//! Screen layout (rows):
//!
//!   0          menu bar         Left  File  Command  Options  Right
//!   1..        two panels       see panel.rs
//!   rows-3     hint line        "Hint: ..."
//!   rows-2     command line     "$ " + whatever is typed
//!   rows-1     key bar          1Help 2Menu 3View ... 10Quit
//!
//! Each key press is turned into a command (CMD_*), and every iteration
//! redraws the whole screen into the back buffer; screen.rs sends only
//! what changed. Modules:
//!
//!   screen.rs  cell buffer + terminal       keys.rs     input decoding
//!   panel.rs   directory panels             dialog.rs   dialogs
//!   menu.rs    menu bar / pull-downs        fileops.rs  copy/move/delete
//!   run.rs     running other programs       util.rs     helpers
//!   viewer.rs  F3 viewer (+ Markdown)       usermenu.rs F2 user menu
//!   skin.rs    all colours                  sys.rs      the C library

mod dialog;
mod fileops;
mod keys;
mod menu;
mod panel;
mod run;
mod screen;
mod skin;
mod sys;
mod usermenu;
mod util;
mod viewer;

#[cfg(target_os = "linux")]
mod os_linux;
#[cfg(target_os = "linux")]
use os_linux as os;
#[cfg(target_os = "macos")]
mod os_macos;
#[cfg(target_os = "macos")]
use os_macos as os;

use dialog::Dialog;
use keys::*;
use menu::{Menu, MenuItem};
use panel::{Opts, Panel, E_EXEC, E_MARKED, SORT_EXT, SORT_MTIME, SORT_NAME, SORT_SIZE};
use screen::*;
use skin::*;
use util::*;

// Everything the user can ask for, from keys, menus or the mouse.
const CMD_NONE: i32 = 0;
const CMD_HELP: i32 = 1;
const CMD_USERMENU: i32 = 2;
const CMD_VIEW: i32 = 3;
const CMD_EDIT: i32 = 4;
const CMD_COPY: i32 = 5;
const CMD_MOVE: i32 = 6;
const CMD_MKDIR: i32 = 7;
const CMD_DELETE: i32 = 8;
const CMD_MENU: i32 = 9;
const CMD_QUIT: i32 = 10;
const CMD_SELECT: i32 = 11;
const CMD_UNSELECT: i32 = 12;
const CMD_INVERT: i32 = 13;
const CMD_SWAP: i32 = 14;
const CMD_RESCAN: i32 = 15;
const CMD_COMPARE: i32 = 16;
const CMD_OUTPUT: i32 = 17;
const CMD_SEARCH: i32 = 18;
const CMD_SORT_NAME: i32 = 19;
const CMD_SORT_EXT: i32 = 20;
const CMD_SORT_SIZE: i32 = 21;
const CMD_SORT_MTIME: i32 = 22;
const CMD_SORT_REVERSE: i32 = 23;
const CMD_HIDDEN: i32 = 24;
const CMD_MIX: i32 = 25;
const CMD_HINTBAR: i32 = 26;
const CMD_INTERNAL_VIEW: i32 = 27;
const CMD_OTHER_TO_CURSOR: i32 = 28;
const CMD_OTHER_TO_HERE: i32 = 29;

// ---- menus ------------------------------------------------------------------

const SEP: MenuItem = MenuItem { label: "", keys: "", cmd: 0 };

static PANEL_ITEMS: [MenuItem; 7] = [
    MenuItem { label: "Sort by &name", keys: "", cmd: CMD_SORT_NAME },
    MenuItem { label: "Sort by &extension", keys: "", cmd: CMD_SORT_EXT },
    MenuItem { label: "Sort by si&ze", keys: "", cmd: CMD_SORT_SIZE },
    MenuItem { label: "Sort by &modify time", keys: "", cmd: CMD_SORT_MTIME },
    MenuItem { label: "Re&verse order", keys: "", cmd: CMD_SORT_REVERSE },
    SEP,
    MenuItem { label: "&Rescan", keys: "C-r", cmd: CMD_RESCAN },
];

static FILE_ITEMS: [MenuItem; 12] = [
    MenuItem { label: "&View", keys: "F3", cmd: CMD_VIEW },
    MenuItem { label: "&Edit", keys: "F4", cmd: CMD_EDIT },
    MenuItem { label: "&Copy", keys: "F5", cmd: CMD_COPY },
    MenuItem { label: "&Rename/Move", keys: "F6", cmd: CMD_MOVE },
    MenuItem { label: "&Mkdir", keys: "F7", cmd: CMD_MKDIR },
    MenuItem { label: "&Delete", keys: "F8", cmd: CMD_DELETE },
    SEP,
    MenuItem { label: "&Select group", keys: "+", cmd: CMD_SELECT },
    MenuItem { label: "U&nselect group", keys: "-", cmd: CMD_UNSELECT },
    MenuItem { label: "&Invert selection", keys: "*", cmd: CMD_INVERT },
    SEP,
    MenuItem { label: "E&xit", keys: "F10", cmd: CMD_QUIT },
];

static COMMAND_ITEMS: [MenuItem; 7] = [
    MenuItem { label: "&Swap panels", keys: "C-u", cmd: CMD_SWAP },
    MenuItem { label: "S&witch panels on/off", keys: "C-o", cmd: CMD_OUTPUT },
    MenuItem { label: "&Compare directories", keys: "C-x d", cmd: CMD_COMPARE },
    MenuItem { label: "&Quick search", keys: "C-s", cmd: CMD_SEARCH },
    SEP,
    MenuItem { label: "Other panel to &cursor", keys: "M-o", cmd: CMD_OTHER_TO_CURSOR },
    MenuItem { label: "Other panel to &here", keys: "M-i", cmd: CMD_OTHER_TO_HERE },
];

static OPTIONS_ITEMS: [MenuItem; 4] = [
    MenuItem { label: "Show &hidden files", keys: "M-.", cmd: CMD_HIDDEN },
    MenuItem { label: "&Mix all files", keys: "", cmd: CMD_MIX },
    MenuItem { label: "Hint &bar visible", keys: "", cmd: CMD_HINTBAR },
    MenuItem { label: "Use internal &viewer", keys: "", cmd: CMD_INTERNAL_VIEW },
];

static MENUS: [Menu; 5] = [
    Menu { title: "&Left", items: &PANEL_ITEMS },
    Menu { title: "&File", items: &FILE_ITEMS },
    Menu { title: "&Command", items: &COMMAND_ITEMS },
    Menu { title: "&Options", items: &OPTIONS_ITEMS },
    Menu { title: "&Right", items: &PANEL_ITEMS },
];
const MENU_LEFT: usize = 0;
const MENU_RIGHT: usize = 4;

static HINTS: [&str; 8] = [
    "Hint: Mark files with Insert or C-t; F5, F6 and F8 then act on all of them.",
    "Hint: Press C-o to see the output of the last command.",
    "Hint: M-o shows the directory under the cursor in the other panel.",
    "Hint: C-s starts a quick search; keep typing to narrow it down.",
    "Hint: Esc followed by a digit works like the F key: Esc 5 is F5.",
    "Hint: Type a command and press Enter to run it here; cd works too.",
    "Hint: C-u swaps the panels; C-x d marks the differences between them.",
    "Hint: Use + and - to mark or unmark files matching a pattern.",
];

static FKEYS: [i32; 10] = [
    CMD_HELP, CMD_USERMENU, CMD_VIEW, CMD_EDIT, CMD_COPY, CMD_MOVE, CMD_MKDIR, CMD_DELETE, CMD_MENU, CMD_QUIT,
];

static HELP_LINES: [&str; 13] = [
    "F2         user menu          F3 on *.md  formatted Markdown",
    "Tab        other panel        Insert C-t  mark file",
    "Enter      open / run         + - *       mark group",
    "F3  View   F4  Edit           C-s         quick search",
    "F5  Copy   F6  Rename/Move    C-r         rescan",
    "F7  Mkdir  F8  Delete         C-u         swap panels",
    "F9  Menu   F10 Quit           C-o         command output",
    "M-.        hidden files       M-o M-i     other panel",
    "C-x d      compare dirs       C-PgUp      parent dir",
    "Esc 1..0   same as F1..F10    M-Enter     name to cmdline",
    "",
    "Type a command and press Enter to run it (cd works too).",
    "Mouse: click selects, double-click opens, right-click marks.",
];

// ---- state ------------------------------------------------------------------

pub struct App {
    panels: Vec<Panel>,
    active: usize,     // index of the active panel
    cmdline: Vec<u8>,  // the command line being typed
    quit: bool,
    ctrl_x: bool,      // C-x prefix pending
    hint_bar: bool,    // Options > Hint bar visible
    internal_view: bool, // F3: built-in viewer, or $PAGER
    hint_no: usize,
    last_click_idx: i32, // for double-click detection
    last_click_us: i64,
    opts: Opts,
    select_pattern: Vec<u8>, // the + and - boxes' text (static in C)
    goto_buf: Vec<u8>,       // the viewer's Goto box (static in C)
}

const CMDLINE_CAP: usize = 1024;

/// "what\n"path"\nstrerror" for an error box.
fn error_text(what: &str, path: &[u8], err: i32) -> Vec<u8> {
    cat(&[what.as_bytes(), b"\n\"", path, b"\"\n", &sys::strerror(err)])
}

/// Does the file start like a program (ELF or #!)? FAT marks every file
/// executable, so Enter checks before trying to run something.
fn looks_runnable(dir: &[u8], name: &[u8]) -> bool {
    let fd = match sys::open_read(&path_join(dir, name)) {
        Ok(fd) => fd,
        Err(_) => return false,
    };
    let mut b = [0u8; 4];
    if sys::read(fd, &mut b).unwrap_or(0) < 2 {
        b[0] = 0;
    }
    let _ = sys::close(fd);
    (b[0] == 0x7F && b[1] == b'E' && b[2] == b'L' && b[3] == b'F') || (b[0] == b'#' && b[1] == b'!')
}

impl App {
    fn show_hint(&self, ui: &Ui) -> bool {
        self.hint_bar && ui.rows >= 16
    }

    // ---- drawing ------------------------------------------------------------

    fn layout(&mut self, ui: &Ui) {
        let h = ui.rows - 3 - if self.show_hint(ui) { 1 } else { 0 };
        let half = ui.cols / 2;
        self.panels[0].x = 0;
        self.panels[0].w = half;
        self.panels[1].x = half;
        self.panels[1].w = ui.cols - half;
        for p in self.panels.iter_mut() {
            p.y = 1;
            p.h = h;
            // keep the cursors in view after a resize
            let c = p.cur;
            p.goto(c);
        }
    }

    fn draw_command_line(&self, ui: &mut Ui, y: i32) {
        let prompt: &[u8] = if sys::geteuid() == 0 { b"# " } else { b"$ " };
        let mut len = utf8_len(&self.cmdline);
        let room = ui.cols - 3;
        let mut i = 0;
        // when the line is too long, show its end
        while len > room {
            utf8_next(&self.cmdline, &mut i);
            len -= 1;
        }
        ui.puts(y, 0, prompt, A_SHELL);
        ui.puts(y, 2, &self.cmdline[i..], A_SHELL);
        ui.cursor(y, 2 + len);
    }

    fn draw(&mut self, ui: &mut Ui) {
        self.layout(ui);
        let (rows, cols) = (ui.rows, ui.cols);
        ui.fill(0, 0, rows, cols, ' ' as u32, A_SHELL);
        menu::menubar_draw(ui, &MENUS, -1);
        self.panels[0].draw(ui, self.active == 0);
        self.panels[1].draw(ui, self.active == 1);
        if self.show_hint(ui) {
            ui.text(rows - 3, 0, cols, HINTS[self.hint_no].as_bytes(), A_SHELL, T_LEFT);
        }
        let keys = ["Help", "Menu", "View", "Edit", "Copy", "RenMov", "Mkdir", "Delete", "PullDn", "Quit"];
        self.draw_command_line(ui, rows - 2);
        menu::keybar_draw(ui, rows - 1, &keys);
    }

    // ---- commands -------------------------------------------------------------

    fn chdir_panel(&mut self, ui: &mut Ui, p: usize, dir: &[u8]) {
        let opts = self.opts;
        match self.panels[p].chdir(dir, opts) {
            Err(e) => ui.dlg_message(b"Error", true, &error_text("Cannot change directory", dir, e)),
            Ok(()) => self.hint_no = (self.hint_no + 1) % HINTS.len(),
        }
    }

    fn reload(&mut self, p: usize) {
        let opts = self.opts;
        let _ = self.panels[p].load(opts);
    }

    fn reload_both(&mut self) {
        self.reload(0);
        self.reload(1);
    }

    fn show_help(&self, ui: &mut Ui) {
        let n = HELP_LINES.len() as i32;
        let mut d = Dialog::new(b"Help", n + 6, 66, 0);
        for (i, l) in HELP_LINES.iter().enumerate() {
            d.label(2 + i as i32, l.as_bytes(), false);
        }
        d.hline(2 + n);
        d.buttons(3 + n, 1, &["&OK"], 0);
        ui.dlg_run(d);
    }

    fn view_current(&mut self, ui: &mut Ui, p: usize) {
        let (name, is_dir) = match self.panels[p].current() {
            Some(e) => (e.name.clone(), e.is_dir()),
            None => return,
        };
        let dir = self.panels[p].path.clone();
        if is_dir {
            self.chdir_panel(ui, p, &name);
        } else if !self.internal_view {
            run::run_with(ui, &dir, "PAGER", "less", &name);
        } else {
            let path = path_join(&dir, &name);
            if let Err(e) = viewer::view_file(ui, &path, &mut self.goto_buf) {
                ui.dlg_message(b"Error", true, &error_text("Cannot view", &path, e));
            }
        }
    }

    /// Enter on an entry: open a directory, run a program, view the rest.
    fn open_current(&mut self, ui: &mut Ui, p: usize) {
        let (name, is_dir, flags) = match self.panels[p].current() {
            Some(e) => (e.name.clone(), e.is_dir(), e.flags),
            None => return,
        };
        let dir = self.panels[p].path.clone();
        if is_dir {
            self.chdir_panel(ui, p, &name);
        } else if flags & E_EXEC != 0 && looks_runnable(&dir, &name) {
            let cmd = cat(&[b"./", &name]);
            run::run_command(ui, &dir, &cmd);
            self.reload(p);
        } else {
            self.view_current(ui, p);
        }
    }

    /// Run what was typed on the command line; "cd" is handled here.
    fn execute_command_line(&mut self, ui: &mut Ui) {
        let p = self.active;
        let line = std::mem::take(&mut self.cmdline);
        let mut s = &line[..];
        while s.first() == Some(&b' ') {
            s = &s[1..];
        }
        if s.starts_with(b"cd") && (s.len() == 2 || s[2] == b' ') {
            let mut dir = &s[2..];
            while dir.first() == Some(&b' ') {
                dir = &dir[1..];
            }
            let home = std::env::var("HOME").ok();
            let target: Vec<u8> = if dir.is_empty() || dir == b"~" {
                match &home {
                    Some(h) => h.as_bytes().to_vec(),
                    None => b"/".to_vec(),
                }
            } else if dir.starts_with(b"~/") && home.is_some() {
                cat(&[home.as_ref().unwrap().as_bytes(), b"/", &dir[2..]])
            } else {
                dir.to_vec()
            };
            self.chdir_panel(ui, p, &target);
        } else if !s.is_empty() {
            let dir = self.panels[p].path.clone();
            run::run_command(ui, &dir, s);
            self.reload_both();
        }
    }

    fn select_group(&mut self, ui: &mut Ui, p: usize, on: bool) {
        let title: &[u8] = if on { b"Select" } else { b"Unselect" };
        if ui.dlg_input_box(title, None, &mut self.select_pattern, 256, 40) {
            let pat = self.select_pattern.clone();
            self.panels[p].mark_glob(&pat, on);
        }
    }

    /// C-x d: mark files that exist only on one side or differ (by size, or
    /// the newer one by date) - mc's "quick" comparison.
    fn compare_dirs(&mut self) {
        self.panels[0].unmark_all();
        self.panels[1].unmark_all();
        for i in 0..self.panels[0].n() {
            let ea = self.panels[0].e[i as usize].clone();
            if ea.is_dir() {
                continue;
            }
            let j = self.panels[1].find(&ea.name);
            if j < 0 || self.panels[1].e[j as usize].is_dir() {
                self.panels[0].mark(i, true);
                continue;
            }
            let (bsize, bmtime) = {
                let eb = &self.panels[1].e[j as usize];
                (eb.size, eb.mtime)
            };
            if ea.size != bsize && ea.mtime == bmtime {
                self.panels[0].mark(i, true);
                self.panels[1].mark(j, true);
            } else if ea.mtime > bmtime {
                self.panels[0].mark(i, true);
            } else if ea.mtime < bmtime {
                self.panels[1].mark(j, true);
            }
        }
        for j in 0..self.panels[1].n() {
            let (is_dir, missing) = {
                let eb = &self.panels[1].e[j as usize];
                (eb.is_dir(), self.panels[0].find(&eb.name) < 0)
            };
            if !is_dir && missing {
                self.panels[1].mark(j, true);
            }
        }
    }

    fn swap_panels(&mut self) {
        self.panels.swap(0, 1);
        self.active = 1 - self.active;
    }

    fn set_sort(&mut self, p: usize, key: i32) {
        self.panels[p].sort = key;
        self.reload(p);
    }

    fn confirm_quit(&mut self, ui: &mut Ui) {
        let msg = b"Do you really want to quit the Midnight Commander?";
        if ui.dlg_query(b"The Midnight Commander", false, 0, msg, &["&Yes", "&No"]) == 0 {
            self.quit = true;
        }
    }

    /// Perform a command. `p` is the panel it applies to (the active one,
    /// or the one whose Left/Right menu it came from).
    fn do_command(&mut self, ui: &mut Ui, cmd: i32, p: usize) {
        let other = 1 - p;
        let opts = self.opts;
        // What a dialog opens over: the screen as the key left it (C
        // repaints it under every dialog; screen.rs keeps a copy).
        self.draw(ui);
        match cmd {
            CMD_HELP => self.show_help(ui),
            CMD_USERMENU => {
                let (a, b) = if p == 0 {
                    let (l, r) = self.panels.split_at_mut(1);
                    (&mut l[0], &mut r[0])
                } else {
                    let (l, r) = self.panels.split_at_mut(1);
                    (&mut r[0], &mut l[0])
                };
                if usermenu::usermenu_run(ui, a, b) {
                    self.reload_both();
                }
            }
            CMD_VIEW => self.view_current(ui, p),
            CMD_EDIT => {
                let cur = self.panels[p].current().map(|e| (e.name.clone(), e.is_dir()));
                if let Some((name, false)) = cur {
                    let dir = self.panels[p].path.clone();
                    run::run_with(ui, &dir, "EDITOR", "vi", &name);
                    self.reload(p);
                }
            }
            CMD_COPY | CMD_MOVE => {
                let dpath = self.panels[other].path.clone();
                let active = p == self.active;
                if fileops::fop_copy(ui, &mut self.panels[p], active, &dpath, cmd == CMD_MOVE) {
                    self.reload_both();
                }
            }
            CMD_MKDIR => {
                if fileops::fop_mkdir(ui, &mut self.panels[p], opts) {
                    self.reload(other);
                }
            }
            CMD_DELETE => {
                let active = p == self.active;
                if fileops::fop_delete(ui, &mut self.panels[p], active) {
                    self.reload_both();
                }
            }
            CMD_MENU => {
                let which = if self.active == 0 { MENU_LEFT } else { MENU_RIGHT };
                let (c, which) = menu::menu_run(ui, &MENUS, which);
                if c != CMD_NONE {
                    self.menu_command(ui, c, which);
                }
            }
            CMD_QUIT => self.confirm_quit(ui),
            CMD_SELECT => self.select_group(ui, p, true),
            CMD_UNSELECT => self.select_group(ui, p, false),
            CMD_INVERT => self.panels[p].invert(),
            CMD_SWAP => self.swap_panels(),
            CMD_RESCAN => self.reload(p),
            CMD_COMPARE => self.compare_dirs(),
            CMD_OUTPUT => run::run_show_output(ui),
            CMD_SEARCH => {
                self.panels[p].searching = true;
                self.panels[p].search.clear();
            }
            CMD_SORT_NAME => self.set_sort(p, SORT_NAME),
            CMD_SORT_EXT => self.set_sort(p, SORT_EXT),
            CMD_SORT_SIZE => self.set_sort(p, SORT_SIZE),
            CMD_SORT_MTIME => self.set_sort(p, SORT_MTIME),
            CMD_SORT_REVERSE => {
                self.panels[p].reverse = !self.panels[p].reverse;
                self.reload(p);
            }
            CMD_HIDDEN => {
                self.opts.show_hidden = !self.opts.show_hidden;
                self.reload_both();
            }
            CMD_MIX => {
                self.opts.mix_files = !self.opts.mix_files;
                self.reload_both();
            }
            CMD_HINTBAR => self.hint_bar = !self.hint_bar,
            CMD_INTERNAL_VIEW => self.internal_view = !self.internal_view,
            CMD_OTHER_TO_CURSOR => {
                let pp = &self.panels[p];
                let target = match pp.current() {
                    Some(e) if e.is_dir() => path_join(&pp.path, &e.name),
                    _ => pp.path.clone(),
                };
                self.chdir_panel(ui, other, &target);
            }
            CMD_OTHER_TO_HERE => {
                let here = self.panels[p].path.clone();
                self.chdir_panel(ui, other, &here);
            }
            _ => {}
        }
    }

    /// A command chosen from the menus: Left and Right act on their panel.
    fn menu_command(&mut self, ui: &mut Ui, cmd: i32, which: usize) {
        let p = if which == MENU_LEFT {
            0
        } else if which == MENU_RIGHT {
            1
        } else {
            self.active
        };
        self.do_command(ui, cmd, p);
    }

    // ---- input ------------------------------------------------------------------

    /// Keys while quick search is on. Returns true if the key was used up.
    fn search_key(&mut self, k: i32) -> bool {
        let p = &mut self.panels[self.active];
        let len = p.search.len();
        if k == k_ctrl(b's') || k == (K_ALT | 's' as i32) {
            if len > 0 {
                let from = p.cur + 1;
                p.search_from(from);
            }
            return true;
        }
        if k == K_BS {
            p.search.pop();
            return true;
        }
        if k >= 32 && k < 256 {
            if len + 1 < 64 {
                p.search.push(k as u8);
                let from = p.cur;
                if !p.search_from(from) {
                    p.search.pop(); // no match: refuse the char
                }
            }
            return true;
        }
        p.searching = false;
        k == K_ESC // other keys end the search and still act
    }

    fn handle_mouse(&mut self, ui: &mut Ui) {
        let m = ui.mouse;
        if m.release {
            return;
        }
        if m.y == 0 && m.button == 0 {
            // menu bar
            let which = menu::menubar_hit(&MENUS, m.x);
            if which >= 0 {
                let (c, which) = menu::menu_run(ui, &MENUS, which as usize);
                if c != CMD_NONE {
                    self.menu_command(ui, c, which);
                }
            }
            return;
        }
        if m.y == ui.rows - 1 && m.button == 0 {
            // key bar
            let f = menu::keybar_hit(ui, m.x);
            let a = self.active;
            self.do_command(ui, FKEYS[(f - 1) as usize], a);
            return;
        }
        for i in 0..2 {
            let p = &mut self.panels[i];
            if m.x < p.x || m.x >= p.x + p.w || m.y < p.y || m.y >= p.y + p.h {
                continue;
            }
            self.active = i;
            p.searching = false;
            if m.button == 64 || m.button == 65 {
                // wheel
                p.move_by(if m.button == 64 { -2 } else { 2 });
                return;
            }
            let idx = p.hit(m.y, m.x);
            if idx < 0 {
                return;
            }
            p.goto(idx);
            if m.button == 2 {
                // right: mark
                let on = p.e[idx as usize].flags & E_MARKED == 0;
                p.mark(idx, on);
            } else if m.button == 0 {
                let t = sys::now_us();
                if idx == self.last_click_idx && t - self.last_click_us < 400000 {
                    self.last_click_idx = -1;
                    self.open_current(ui, i);
                } else {
                    self.last_click_idx = idx;
                    self.last_click_us = t;
                }
            }
            return;
        }
    }

    fn handle_key(&mut self, ui: &mut Ui, k: i32) {
        let a = self.active;
        let rows = self.panels[a].list_rows();
        if self.panels[a].searching && self.search_key(k) {
            return;
        }
        if self.ctrl_x {
            // second key of a C-x sequence
            self.ctrl_x = false;
            if k == 'd' as i32 || k == k_ctrl(b'd') {
                self.compare_dirs();
            }
            return;
        }
        if k >= k_f(1) && k <= k_f(10) {
            self.do_command(ui, FKEYS[(k - k_f(1)) as usize], a);
            return;
        }
        let p = &mut self.panels[a];
        match k {
            K_UP => p.move_by(-1),
            K_DOWN => p.move_by(1),
            K_PGUP => p.move_by(-(rows - 1)),
            K_PGDN => p.move_by(rows - 1),
            K_HOME => p.goto(0),
            K_END => {
                let n = p.n();
                p.goto(n - 1)
            }
            K_CTRL_PGUP => self.chdir_panel(ui, a, b".."),
            K_CTRL_PGDN => {
                let dir = match p.current() {
                    Some(e) if e.is_dir() => Some(e.name.clone()),
                    _ => None,
                };
                if let Some(d) = dir {
                    self.chdir_panel(ui, a, &d);
                }
            }
            K_TAB => {
                p.searching = false;
                self.active = 1 - a;
            }
            K_ENTER => {
                if !self.cmdline.is_empty() {
                    self.execute_command_line(ui);
                } else {
                    self.open_current(ui, a);
                }
            }
            K_BS => {
                let mut len = self.cmdline.len();
                while len > 0 {
                    len -= 1;
                    if self.cmdline[len] & 0xC0 != 0x80 {
                        break;
                    }
                }
                self.cmdline.truncate(len);
            }
            K_ESC => self.cmdline.clear(),
            K_MOUSE => self.handle_mouse(ui),
            _ => {
                if k == K_INS || k == k_ctrl(b't') {
                    if p.n() > 0 {
                        let cur = p.cur;
                        let on = p.e[cur as usize].flags & E_MARKED == 0;
                        p.mark(cur, on);
                        p.move_by(1);
                    }
                } else if k == (K_ALT | K_ENTER) {
                    // put the file name on the command line
                    if let Some(e) = p.current() {
                        if self.cmdline.len() + e.name.len() + 2 < CMDLINE_CAP {
                            let name = e.name.clone();
                            self.cmdline.extend_from_slice(&name);
                            self.cmdline.push(b' ');
                        }
                    }
                } else if k == k_ctrl(b'r') {
                    self.reload(a);
                } else if k == k_ctrl(b'u') {
                    self.swap_panels();
                } else if k == k_ctrl(b'o') {
                    run::run_show_output(ui);
                } else if k == k_ctrl(b's') || k == (K_ALT | 's' as i32) {
                    self.do_command(ui, CMD_SEARCH, a);
                } else if k == k_ctrl(b'x') {
                    self.ctrl_x = true;
                } else if k == k_ctrl(b'l') {
                    ui.invalidate();
                } else if k == (K_ALT | '.' as i32) {
                    self.do_command(ui, CMD_HIDDEN, a);
                } else if k == (K_ALT | 'o' as i32) {
                    self.do_command(ui, CMD_OTHER_TO_CURSOR, a);
                } else if k == (K_ALT | 'i' as i32) {
                    self.do_command(ui, CMD_OTHER_TO_HERE, a);
                } else if self.cmdline.is_empty() && (k == '+' as i32 || k == '-' as i32 || k == '*' as i32) {
                    // + - * act on marks only while the command line is empty
                    let c = if k == '+' as i32 {
                        CMD_SELECT
                    } else if k == '-' as i32 {
                        CMD_UNSELECT
                    } else {
                        CMD_INVERT
                    };
                    self.do_command(ui, c, a);
                } else if k >= 32 && k < 256 && self.cmdline.len() + 1 < CMDLINE_CAP {
                    self.cmdline.push(k as u8);
                }
            }
        }
    }
}

// ---- main ---------------------------------------------------------------------

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && (args[1] == "-h" || args[1] == "--help") {
        println!("usage: {} [left-dir [right-dir]]", args[0]);
        return;
    }
    let cwd = sys::getcwd().unwrap_or_else(|| b"/".to_vec());
    let opts = Opts { show_hidden: true, mix_files: false };

    // Panels start in the given directories (relative to cwd), else in
    // the current one.
    let mut panels = Vec::new();
    for i in 0..2 {
        let arg: &[u8] = if args.len() > 1 + i { args[1 + i].as_bytes() } else { b"." };
        let path = if arg.first() == Some(&b'/') { arg.to_vec() } else { path_join(&cwd, arg) };
        let mut p = Panel::new(&path);
        if let Err(e) = p.load(opts) {
            let msg = cat(&[b"mc: ", &path, b": ", &sys::strerror(e), b"\n"]);
            let _ = sys::write_all(2, &msg);
            std::process::exit(1);
        }
        panels.push(p);
    }

    let mut ui = Ui::new();
    if ui.open().is_err() {
        let _ = sys::write_all(2, b"mc: needs a terminal\n");
        std::process::exit(1);
    }
    let mut app = App {
        panels,
        active: 0,
        cmdline: Vec::new(),
        quit: false,
        ctrl_x: false,
        hint_bar: true,
        internal_view: true,
        hint_no: 0,
        last_click_idx: -1,
        last_click_us: 0,
        opts,
        select_pattern: b"*".to_vec(),
        goto_buf: Vec::new(),
    };

    while !app.quit {
        app.draw(&mut ui);
        ui.flush();
        let k = ui.key_get(-1);
        if k == K_QUIT {
            break;
        }
        if k == K_RESIZE {
            ui.update_size();
        } else if k != K_NONE {
            app.handle_key(&mut ui, k);
        }
    }
    ui.close();
}
