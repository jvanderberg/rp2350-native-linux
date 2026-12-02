//! fileops.rs - copy, move, delete and mkdir, with mc's dialogs.
//!
//! Each operation works on the panel's selection (the marked files, or the
//! one under the cursor), asks for confirmation/target the way mc does,
//! shows a progress box while it runs and reports errors with Skip/Abort.
//! Esc during the progress box aborts. Files that were processed
//! successfully are unmarked. The caller rescans the panels afterwards.
//!
//! Everything is done in-process with plain system calls (no cp/mv/rm
//! child processes): directories are walked recursively, regular files are
//! copied through a buffer, symlinks are recreated, and modes and
//! modification times are preserved. A move is a rename() when source and
//! target are on the same filesystem, otherwise copy + delete.

use crate::dialog::Dialog;
use crate::keys::*;
use crate::os;
use crate::panel::Panel;
use crate::screen::Ui;
use crate::sys;
use crate::util::*;

/// Answers that apply to the rest of an operation.
#[derive(Clone, Copy, PartialEq)]
enum Ans {
    Ask,
    All,
    None,
}

/// State of one running operation. Its progress box is the dialog at
/// ui.dlgs[dlg]; widgets `line1`.. are indexes into it.
struct Job {
    overwrite: Ans, // for existing targets
    recurse: Ans,   // for non-empty dirs
    aborted: bool,
    errors: i32,
    files: i32, // files processed so far
    last_draw: i64,
    dlg: usize,
    line1: usize,
    line2: usize,
    gauge: usize, // usize::MAX: none
    line3: usize,
    buf: Vec<u8>,
}

fn job_init(ui: &mut Ui, verb: &str, with_target: bool) -> Job {
    let w = if ui.cols - 8 < 64 { ui.cols - 8 } else { 64 };
    let mut d = Dialog::new(verb.as_bytes(), if with_target { 10 } else { 8 }, w, 0);
    let line1 = d.label(2, b"", false);
    let mut line2 = usize::MAX;
    let mut gauge = usize::MAX;
    if with_target {
        line2 = d.label(3, b"", false);
        gauge = d.gauge(4);
    }
    let line3 = d.label(if with_target { 5 } else { 3 }, b"", false);
    d.hline(if with_target { 6 } else { 4 });
    d.buttons(if with_target { 7 } else { 5 }, 1, &["&Abort"], 0);
    let dlg = ui.dlg_show(d);
    Job {
        overwrite: Ans::Ask,
        recurse: Ans::Ask,
        aborted: false,
        errors: 0,
        files: 0,
        last_draw: 0,
        dlg,
        line1,
        line2,
        gauge,
        line3,
        buf: vec![0u8; 16384],
    }
}

fn job_done(ui: &mut Ui, _j: &Job) {
    ui.dlg_hide();
}

impl Job {
    fn set_gauge(&self, ui: &mut Ui, v: i32) {
        if self.gauge != usize::MAX {
            ui.dlgs[self.dlg].wd[self.gauge].value = v;
        }
    }

    /// Redraw the progress box (at most ~10 times a second unless forced)
    /// and check whether the user wants to abort.
    fn progress(&mut self, ui: &mut Ui, force: bool) {
        let t = sys::now_us();
        if !force && t - self.last_draw < 100000 {
            return;
        }
        self.last_draw = t;
        ui.dlgs[self.dlg].wd[self.line3].text = format!("Files processed: {}", self.files).into_bytes();
        ui.dlg_redraw();
        loop {
            let k = ui.key_get(0);
            if k == K_NONE {
                break;
            }
            if k == K_RESIZE {
                ui.update_size();
            } else if k == K_ESC
                || k == K_ENTER
                || k == K_QUIT
                || k == 'a' as i32
                || k == 'A' as i32
                || k == (K_ALT | 'a' as i32)
                || (k == K_MOUSE && !ui.mouse.release)
            {
                self.aborted = true;
            }
        }
    }

    fn set_paths(&self, ui: &mut Ui, src: &[u8], dst: Option<&[u8]>) {
        let what: &[u8] = if dst.is_some() { b"Source" } else { b"Deleting" };
        ui.dlgs[self.dlg].wd[self.line1].text = cat(&[what, b": ", src]);
        if let Some(d) = dst {
            ui.dlgs[self.dlg].wd[self.line2].text = cat(&[b"Target: ", d]);
        }
        self.set_gauge(ui, 0);
    }

    /// Report a failed system call: Skip continues, Abort stops the job.
    fn fail(&mut self, ui: &mut Ui, what: &str, path: &[u8], err: i32) {
        self.errors += 1;
        let msg = cat(&[what.as_bytes(), b" \"", path, b"\"\n", &sys::strerror(err)]);
        if ui.dlg_query(b"Error", true, 0, &msg, &["&Skip", "&Abort"]) != 0 {
            self.aborted = true;
        }
    }

    /// An existing target: may we replace it?
    fn may_overwrite(&mut self, ui: &mut Ui, dst: &[u8]) -> bool {
        if self.overwrite != Ans::Ask {
            return self.overwrite == Ans::All;
        }
        let msg = cat(&[b"Target file \"", path_base(dst), b"\" already exists!\nOverwrite it?"]);
        let r = ui.dlg_query(b"File exists", true, 0, &msg, &["&Yes", "&No", "A&ll", "Non&e", "&Abort"]);
        match r {
            0 => return true,
            1 => return false,
            2 => {
                self.overwrite = Ans::All;
                return true;
            }
            3 => {
                self.overwrite = Ans::None;
                return false;
            }
            _ => {}
        }
        self.aborted = true;
        false
    }

    // ---- delete ---------------------------------------------------------------

    /// Remove a file or a whole tree. `ask` makes a non-empty top-level
    /// directory prompt first (nested ones were covered by that answer).
    fn delete_tree(&mut self, ui: &mut Ui, path: &[u8], ask: bool) {
        if self.aborted {
            return;
        }
        let st = match sys::lstat(path) {
            Ok(st) => st,
            Err(e) => {
                self.fail(ui, "Cannot stat", path, e);
                return;
            }
        };
        self.set_paths(ui, path, None);
        self.progress(ui, false);

        if sys::s_isdir(st.mode) {
            if ask && !dir_is_empty(path) {
                let mut r = match self.recurse {
                    Ans::All => 0,
                    Ans::None => 1,
                    Ans::Ask => -1,
                };
                if r < 0 {
                    let msg = cat(&[b"Directory \"", path_base(path), b"\" not empty.\nDelete it recursively?"]);
                    r = ui.dlg_query(b"Delete", true, 0, &msg, &["&Yes", "&No", "A&ll", "Non&e", "&Abort"]);
                    if r == 2 {
                        self.recurse = Ans::All;
                    }
                    if r == 3 {
                        self.recurse = Ans::None;
                    }
                    if r < 0 || r == 4 {
                        self.aborted = true;
                        return;
                    }
                }
                if r == 1 || r == 3 {
                    self.errors += 1; // skipped: keep it marked
                    return;
                }
            }
            let names = match sys::read_dir(path) {
                Ok(n) => n,
                Err(e) => {
                    self.fail(ui, "Cannot open directory", path, e);
                    return;
                }
            };
            for name in names {
                if self.aborted {
                    break;
                }
                if name == b"." || name == b".." {
                    continue;
                }
                let child = cat(&[path, b"/", &name]);
                self.delete_tree(ui, &child, false);
            }
            if !self.aborted {
                if let Err(e) = sys::rmdir(path) {
                    self.fail(ui, "Cannot remove directory", path, e);
                }
            }
        } else if let Err(e) = sys::unlink(path) {
            self.fail(ui, "Cannot delete file", path, e);
        } else {
            self.files += 1;
        }
    }

    // ---- copy -----------------------------------------------------------------

    fn copy_regular(&mut self, ui: &mut Ui, src: &[u8], dst: &[u8], st: &sys::Stat) {
        let fin = match sys::open_read(src) {
            Ok(fd) => fd,
            Err(e) => {
                self.fail(ui, "Cannot open source file", src, e);
                return;
            }
        };
        let fout = match sys::create(dst, st.mode & 0o7777) {
            Ok(fd) => fd,
            Err(e) => {
                self.fail(ui, "Cannot create target file", dst, e);
                let _ = sys::close(fin);
                return;
            }
        };
        let mut done: i64 = 0;
        let mut buf = std::mem::take(&mut self.buf);
        while !self.aborted {
            let n = match sys::read(fin, &mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) => {
                    self.fail(ui, "Cannot read source file", src, e);
                    break;
                }
            };
            if let Err(e) = sys::write_all(fout, &buf[..n]) {
                self.fail(ui, "Cannot write target file", dst, e);
                self.aborted = true; // a full disk won't get better
                break;
            }
            done += n as i64;
            if st.size > 0 {
                self.set_gauge(ui, (done * 1000 / st.size) as i32);
            }
            self.progress(ui, false);
        }
        self.buf = buf;
        let _ = sys::close(fin);
        if let Err(e) = sys::close(fout) {
            if !self.aborted {
                self.fail(ui, "Cannot close target file", dst, e);
            }
        }
        if self.aborted {
            let _ = sys::unlink(dst); // don't leave half a file behind
            return;
        }
        let _ = sys::chmod(dst, st.mode & 0o7777);
        sys::utimes(dst, st.atime, st.mtime);
        self.files += 1;
    }

    fn copy_tree(&mut self, ui: &mut Ui, src: &[u8], dst: &[u8]) {
        if self.aborted {
            return;
        }
        let st = match sys::lstat(src) {
            Ok(st) => st,
            Err(e) => {
                self.fail(ui, "Cannot stat source", src, e);
                return;
            }
        };
        self.set_paths(ui, src, Some(dst));
        self.progress(ui, false);
        let dt = sys::lstat(dst).ok();
        if let Some(d) = dt {
            if st.dev == d.dev && st.ino == d.ino {
                self.fail(ui, "Cannot copy a file onto itself:", src, os::EINVAL);
                return;
            }
        }

        if sys::s_isdir(st.mode) {
            if path_inside(dst, src) {
                self.fail(ui, "Cannot copy a directory into itself:", src, os::EINVAL);
                return;
            }
            match dt {
                Some(d) if !sys::s_isdir(d.mode) => {
                    self.fail(ui, "Cannot overwrite file with directory", dst, os::ENOTDIR);
                    return;
                }
                None => {
                    if let Err(e) = sys::mkdir(dst, (st.mode & 0o7777) | 0o700) {
                        self.fail(ui, "Cannot create directory", dst, e);
                        return;
                    }
                }
                _ => {}
            }
            let names = match sys::read_dir(src) {
                Ok(n) => n,
                Err(e) => {
                    self.fail(ui, "Cannot open directory", src, e);
                    return;
                }
            };
            for name in names {
                if self.aborted {
                    break;
                }
                if name == b"." || name == b".." {
                    continue;
                }
                let s = cat(&[src, b"/", &name]);
                let t = cat(&[dst, b"/", &name]);
                self.copy_tree(ui, &s, &t);
            }
            let _ = sys::chmod(dst, st.mode & 0o7777);
            sys::utimes(dst, st.atime, st.mtime);
            return;
        }

        if let Some(d) = dt {
            if sys::s_isdir(d.mode) {
                self.fail(ui, "Cannot overwrite directory", dst, os::EISDIR);
                return;
            }
            if !self.may_overwrite(ui, dst) {
                return;
            }
            if sys::s_islnk(d.mode) || !sys::s_isreg(st.mode) {
                let _ = sys::unlink(dst);
            }
        }

        if sys::s_isreg(st.mode) {
            self.copy_regular(ui, src, dst, &st);
        } else if sys::s_islnk(st.mode) {
            match sys::readlink(src) {
                Err(e) => self.fail(ui, "Cannot read link", src, e),
                Ok(target) => match sys::symlink(&target, dst) {
                    Err(e) => self.fail(ui, "Cannot create link", dst, e),
                    Ok(()) => self.files += 1,
                },
            }
        } else if sys::s_isfifo(st.mode) {
            match sys::mkfifo(dst, st.mode & 0o7777) {
                Err(e) => self.fail(ui, "Cannot create fifo", dst, e),
                Ok(()) => self.files += 1,
            }
        } else {
            self.fail(ui, "Cannot copy special file", src, os::ENOTSUP);
        }
    }

    fn move_tree(&mut self, ui: &mut Ui, src: &[u8], dst: &[u8]) {
        let errors = self.errors;
        if self.aborted {
            return;
        }
        self.set_paths(ui, src, Some(dst));
        self.progress(ui, false);
        let st = match sys::lstat(src) {
            Ok(st) => st,
            Err(e) => {
                self.fail(ui, "Cannot stat source", src, e);
                return;
            }
        };
        if sys::s_isdir(st.mode) && path_inside(dst, src) {
            self.fail(ui, "Cannot move a directory into itself:", src, os::EINVAL);
            return;
        }
        if let Ok(dt) = sys::lstat(dst) {
            if st.dev == dt.dev && st.ino == dt.ino {
                return; // same file: nothing to do
            }
            if sys::s_isdir(dt.mode) || sys::s_isdir(st.mode) {
                self.fail(ui, "Cannot move over existing", dst, os::EEXIST);
                return;
            }
            if !self.may_overwrite(ui, dst) {
                return;
            }
        }
        match sys::rename(src, dst) {
            Ok(()) => {
                self.files += 1;
                return;
            }
            Err(e) if e != os::EXDEV => {
                self.fail(ui, "Cannot move", src, e);
                return;
            }
            Err(_) => {}
        }
        // Different filesystem: copy, then delete the original if all of
        // the copy succeeded.
        self.copy_tree(ui, src, dst);
        if !self.aborted && self.errors == errors {
            self.recurse = Ans::All;
            self.delete_tree(ui, src, false);
        }
    }
}

fn dir_is_empty(path: &[u8]) -> bool {
    match sys::read_dir(path) {
        Ok(names) => names.iter().all(|n| n == b"." || n == b".."),
        Err(_) => true,
    }
}

// ---- the operations -----------------------------------------------------------

/// F5 / F6: copy or move the selection of `sp`; the target defaults to the
/// directory shown in `dp`. `active`: sp is the active panel. Returns
/// true if anything may have changed.
pub fn fop_copy(ui: &mut Ui, sp: &mut Panel, active: bool, dp_path: &[u8], mv: bool) -> bool {
    let verb = if mv { "Move" } else { "Copy" };
    let idx = sp.selection();
    if idx.is_empty() {
        return false;
    }
    let prompt = if idx.len() == 1 {
        let e = &sp.e[idx[0]];
        cat(&[
            verb.as_bytes(),
            if sys::s_isdir(e.mode) { b" directory \"" } else { b" file \"" },
            &e.name,
            b"\" to:",
        ])
    } else {
        format!("{} {} files/directories to:", verb, idx.len()).into_bytes()
    };
    let mut dest = cat(&[dp_path, if dp_path == b"/" { b"" } else { b"/" }]);
    if !ui.dlg_input_box(verb.as_bytes(), Some(&prompt), &mut dest, 4096, 68) || dest.is_empty() {
        return false;
    }

    // A relative target is relative to the source panel.
    if dest[0] != b'/' {
        dest = path_join(&sp.path, &dest);
    }
    let into_dir = dest.last() == Some(&b'/') || sys::is_dir(&dest);
    let dest = path_normalize(&dest);
    if idx.len() > 1 && !into_dir {
        let msg = cat(&[b"Target \"", &dest, b"\" is not a directory"]);
        ui.dlg_message(b"Error", true, &msg);
        return false;
    }

    let mut j = job_init(ui, verb, true);
    for &i in idx.iter() {
        if j.aborted {
            break;
        }
        let name = sp.e[i].name.clone();
        let src = path_normalize(&cat(&[&sp.path, b"/", &name]));
        let dst = if into_dir { path_normalize(&cat(&[&dest, b"/", &name])) } else { dest.clone() };
        let errors = j.errors;
        if mv {
            j.move_tree(ui, &src, &dst);
        } else {
            j.copy_tree(ui, &src, &dst);
        }
        if !j.aborted && j.errors == errors {
            sp.mark(i as i32, false);
            redraw_under(ui, sp, active);
        }
    }
    job_done(ui, &j);
    true
}

/// The panel changed under the progress box: C's dialogs repaint the
/// main screen on every redraw, so draw it into what the box covers.
fn redraw_under(ui: &mut Ui, p: &Panel, active: bool) {
    if ui.swap_bg() {
        p.draw(ui, active);
        ui.swap_bg();
    }
}

/// F8: delete the selection, asking before recursing into directories.
pub fn fop_delete(ui: &mut Ui, p: &mut Panel, active: bool) -> bool {
    let idx = p.selection();
    if idx.is_empty() {
        return false;
    }
    let msg = if idx.len() == 1 {
        let e = &p.e[idx[0]];
        cat(&[
            if sys::s_isdir(e.mode) { b"Delete directory\n\"" } else { b"Delete file\n\"" },
            &e.name,
            b"\"?",
        ])
    } else {
        format!("Delete {} files/directories?", idx.len()).into_bytes()
    };
    if ui.dlg_query(b"Delete", true, 0, &msg, &["&Yes", "&No"]) != 0 {
        return false;
    }

    let mut j = job_init(ui, "Delete", false);
    for &i in idx.iter() {
        if j.aborted {
            break;
        }
        let path = cat(&[&p.path, b"/", &p.e[i].name]);
        let errors = j.errors;
        j.delete_tree(ui, &path, true);
        if !j.aborted && j.errors == errors {
            p.mark(i as i32, false);
            redraw_under(ui, p, active);
        }
    }
    job_done(ui, &j);
    true
}

/// F7: ask for a name and create it (with parents, like mkdir -p). The
/// panel is reloaded with the cursor on the new directory.
pub fn fop_mkdir(ui: &mut Ui, p: &mut Panel, opts: crate::panel::Opts) -> bool {
    let mut name = Vec::new();
    if !ui.dlg_input_box(b"Create a new Directory", Some(b"Enter directory name:"), &mut name, 256, 0) || name.is_empty() {
        return false;
    }
    let path = if name[0] == b'/' { path_normalize(&name) } else { path_normalize(&path_join(&p.path, &name)) };

    // mkdir -p: create each missing component in turn.
    let mut i = 1;
    loop {
        if i == path.len() || path[i] == b'/' {
            if let Err(e) = sys::mkdir(&path[..i], 0o777) {
                if e != os::EEXIST {
                    let msg = cat(&[b"Cannot create directory\n\"", &path[..i], b"\"\n", &sys::strerror(e)]);
                    ui.dlg_message(b"Error", true, &msg);
                    return true;
                }
            }
            if i == path.len() {
                break;
            }
        }
        i += 1;
    }
    let _ = p.load(opts);
    // Put the cursor on the new directory if it is in this panel.
    let first = match name.iter().position(|&c| c == b'/') {
        Some(k) => &name[..k],
        None => &name[..],
    };
    let idx = p.find(first);
    if idx >= 0 {
        p.goto(idx);
    }
    true
}
