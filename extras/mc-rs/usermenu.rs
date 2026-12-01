//! usermenu.rs - the F2 user menu: shell snippets picked from a list.
//!
//! The menu is read from the first of these that exists:
//!   .mc.menu in the active panel's directory
//!   ~/.config/mc/menu
//!   ~/.mc/menu
//! and otherwise a built-in default suited to the board. The format is
//! mc's (a subset of it):
//!   # comment
//!   shell_patterns=1        conditions use shell wildcards (0: regexes)
//!   + f *.c                 condition for the next entry (see below)
//!   c   Compile with tcc    hotkey, then the title
//!       tcc -o %b %f        indented lines: the shell commands
//!
//! Conditions are tests joined left to right by & and |, each optionally
//! negated with !:
//!   f pattern   the current file name matches       (F: other panel)
//!   d pattern   the current directory matches       (D: other panel)
//!   t types     the current entry is one of: r regular file, d directory,
//!               l link, x executable, t "files are marked"  (T: other)
//!   x file      `file` is executable
//! A line starting with '=' instead of '+' makes the entry the initially
//! selected one when its condition holds.
//!
//! Macros in commands (file names come shell-quoted):
//!   %f %p  current file       %b  without its extension    %x  extension
//!   %d     current directory  %s  marked files, or the current one
//!   %t     marked files       %u  marked files, unmarked afterwards
//!   %F %D %S %T  the same for the other panel
//!   %{prompt}    ask for text  %%  a literal %

use crate::dialog::{Dialog, DLG_MENU};
use crate::os;
use crate::panel::{Panel, E_EXEC, E_LINK, E_MARKED};
use crate::run;
use crate::screen::Ui;
use crate::sys;
use crate::util::*;

/// Used when no menu file exists. Commands only use BusyBox tools.
const DEFAULT_MENU: &str = "# Default user menu. To change it, save your own as ~/.config/mc/menu,
# or as .mc.menu in a directory to use it there only.
shell_patterns=1

+ f *.c
c       Compile this file with tcc
        tcc -Wall -o %b %f && echo \"built ./%b\"

+ f *.c
r       Compile and run this file
        tcc -Wall -o %b %f && ./%b

+ x build.sh
b       Run ./build.sh here
        sh ./build.sh

+ f *.tar | f *.tar.gz | f *.tgz
x       Extract this archive here
        case %f in *.tar) tar xf %f ;; *) gunzip -c %f | tar xf - ;; esac

+ f *.zip
x       Extract this archive here
        unzip %f

+ f *.gz & ! f *.tar.gz
u       Uncompress (keeps the .gz)
        gunzip -c %f > %b

+ t r & ! f *.gz
z       Compress with gzip (keeps the original)
        gzip -c %f > %f.gz

+ t d & ! f ..
a       Archive this directory into the other panel
        tar cf - %f | gzip > %D/%f.tar.gz

+ t r
h       Hex dump
        hexdump -C %f | less

+ t rt
m       MD5 checksums of the marked files
        md5sum %s

+ t rt
w       Count lines, words and bytes
        wc %s

d       Disk usage of everything here
        du -sk * .[!.]* 2>/dev/null | sort -n

f       Find files by name...
        find . -name '%{File name pattern, e.g. *.c:}'

g       Search inside files (grep)...
        grep -rn '%{Text to look for:}' .

s       Copy to another machine (scp)...
        scp -r %s '%{Destination, e.g. user@host:/path:}'
";

struct UEntry {
    hotkey: u8,
    label: Vec<u8>, // the entry line as shown in the menu
    cmd: Vec<u8>,   // its command lines, joined by '\n'
    visible: bool,
    is_default: bool,
}

/// The panels a menu works on, and how its patterns are written.
struct Ctx<'a> {
    p: &'a mut Panel,
    other: &'a mut Panel,
    shell_patterns: bool,
}

/// Append a file name quoted for the shell (left bare when safe).
fn push_quoted(b: &mut Vec<u8>, s: &[u8]) {
    let safe = |c: u8| c.is_ascii_alphanumeric() || b"_-+.,/:=@%^".contains(&c);
    if !s.is_empty() && s.iter().all(|&c| safe(c)) {
        b.extend_from_slice(s);
        return;
    }
    b.push(b'\'');
    for &c in s {
        if c == b'\'' {
            b.extend_from_slice(b"'\\''");
        } else {
            b.push(c);
        }
    }
    b.push(b'\'');
}

// ---- reading the menu --------------------------------------------------------

fn read_file(path: &[u8]) -> Option<Vec<u8>> {
    let fd = sys::open_read(path).ok()?;
    let st = match sys::fstat(fd) {
        Ok(st) if sys::s_isreg(st.mode) && st.size <= 65536 => st,
        _ => {
            let _ = sys::close(fd);
            return None;
        }
    };
    let mut buf = vec![0u8; st.size as usize];
    let n = sys::read(fd, &mut buf).unwrap_or(0);
    let _ = sys::close(fd);
    buf.truncate(n);
    Some(buf)
}

fn load_menu(dir: &[u8]) -> Vec<u8> {
    if let Some(t) = read_file(&path_join(dir, b".mc.menu")) {
        return t;
    }
    if let Ok(home) = std::env::var("HOME") {
        let h = home.as_bytes();
        if let Some(t) = read_file(&cat(&[h, b"/.config/mc/menu"])) {
            return t;
        }
        if let Some(t) = read_file(&cat(&[h, b"/.mc/menu"])) {
            return t;
        }
    }
    DEFAULT_MENU.as_bytes().to_vec()
}

// ---- conditions ----------------------------------------------------------------

/// An extended regular expression search (regcomp/regexec). regex_t is a
/// byte buffer, big enough for musl's and macOS's.
fn regex_match(pattern: &[u8], s: &[u8]) -> bool {
    let mut re = [0u8; 128];
    let p = sys::cstr(pattern);
    let cs = sys::cstr(s);
    unsafe {
        if os::regcomp(re.as_mut_ptr(), p.as_ptr(), os::REG_EXTENDED | os::REG_NOSUB) != 0 {
            return false;
        }
        let r = os::regexec(re.as_ptr(), cs.as_ptr(), 0, std::ptr::null_mut(), 0) == 0;
        os::regfree(re.as_mut_ptr());
        r
    }
}

impl Ctx<'_> {
    fn matches(&self, pattern: &[u8], s: &[u8]) -> bool {
        if self.shell_patterns {
            sys::fnmatch(pattern, s)
        } else {
            regex_match(pattern, s)
        }
    }

    /// The panel a macro or test letter is about: upper case is the other.
    fn panel(&self, op: u8) -> &Panel {
        if op.is_ascii_uppercase() {
            &*self.other
        } else {
            &*self.p
        }
    }

    fn test(&self, op: u8, arg: &[u8]) -> bool {
        let p = self.panel(op);
        let e = p.current();
        match op {
            b'f' | b'F' => match e {
                Some(e) => self.matches(arg, &e.name),
                None => false,
            },
            b'd' | b'D' => self.matches(arg, &p.path),
            b't' | b'T' => type_is(p, arg),
            b'x' => sys::access_x(&path_join(&self.p.path, arg)).is_ok(),
            _ => false,
        }
    }

    /// Evaluate "f *.c & ! t d | x build.sh", left to right.
    fn eval_condition(&self, s: &[u8]) -> bool {
        let mut value: i32 = -1;
        let mut negate = false;
        let mut join = b'&';
        let mut i = 0;
        loop {
            while i < s.len() && (s[i] == b' ' || s[i] == b'\t') {
                i += 1;
            }
            if i >= s.len() || s[i] == b'\n' {
                break;
            }
            if s[i] == b'&' || s[i] == b'|' {
                join = s[i];
                i += 1;
                continue;
            }
            if s[i] == b'!' {
                negate = !negate;
                i += 1;
                continue;
            }
            let op = s[i];
            i += 1;
            while i < s.len() && (s[i] == b' ' || s[i] == b'\t') {
                i += 1;
            }
            let start = i;
            while i < s.len() && s[i] != b' ' && s[i] != b'\t' && s[i] != b'\n' {
                i += 1;
            }
            let end = if i - start > 255 { start + 255 } else { i };
            let mut t = self.test(op, &s[start..end]);
            if negate {
                t = !t;
            }
            negate = false;
            let tv = if t { 1 } else { 0 };
            if value < 0 {
                value = tv;
            } else if join == b'|' {
                value = if value != 0 || t { 1 } else { 0 };
            } else {
                value = if value != 0 && t { 1 } else { 0 };
            }
        }
        value != 0
    }

    /// Split the menu text into entries, evaluating conditions as we go.
    fn parse_menu(&mut self, text: &[u8]) -> Vec<UEntry> {
        let mut e: Vec<UEntry> = Vec::new();
        let mut cond = true;
        let mut def = false;
        let mut cmd: Vec<u8> = Vec::new();
        let lines = split_bytes(text, b'\n');
        for line in lines {
            if line.starts_with(b"shell_patterns=") {
                self.shell_patterns = strtol(&line[15..]) != 0;
            } else if line.is_empty() || line[0] == b'#' {
                continue;
            } else if line[0] == b'+' || line[0] == b'=' {
                let second = if line.len() > 1 { line[1] } else { 0 };
                let is_def = line[0] == b'=' || second == b'=';
                let skip = 1 + if second == b'+' || second == b'=' { 1 } else { 0 };
                let ok = self.eval_condition(&line[skip..]);
                if is_def {
                    def = ok;
                }
                if line[0] == b'+' || second == b'+' {
                    cond = ok;
                }
            } else if line[0] == b' ' || line[0] == b'\t' {
                if let Some(last) = e.last_mut() {
                    // a command line
                    let mut k = 0;
                    while k < line.len() && (line[k] == b' ' || line[k] == b'\t') {
                        k += 1;
                    }
                    if !cmd.is_empty() {
                        cmd.push(b'\n');
                    }
                    cmd.extend_from_slice(&line[k..]);
                    last.cmd = cmd.clone();
                }
            } else {
                // a new entry
                let mut label = Vec::new();
                for &c in line.iter() {
                    if label.len() >= 256 - 9 {
                        break;
                    }
                    if c == b'\t' {
                        // expand tabs for display
                        loop {
                            label.push(b' ');
                            if label.len() % 8 == 0 {
                                break;
                            }
                        }
                    } else {
                        label.push(c);
                    }
                }
                e.push(UEntry { hotkey: line[0], label, cmd: Vec::new(), visible: cond, is_default: def && cond });
                cmd.clear();
                cond = true;
                def = false;
            }
        }
        e
    }

    // ---- macros ----------------------------------------------------------------

    fn add_names(&self, b: &mut Vec<u8>, op: u8, marked_only: bool) {
        let p = self.panel(op);
        let mut first = true;
        for e in p.e.iter() {
            if e.flags & E_MARKED != 0 {
                if !first {
                    b.push(b' ');
                }
                push_quoted(b, &e.name);
                first = false;
            }
        }
        if first && !marked_only {
            if let Some(e) = p.current() {
                push_quoted(b, &e.name);
            }
        }
    }

    /// Expand the macros of `cmd`. None if a %{prompt} was cancelled; the
    /// bool is set when %u was used.
    fn expand(&self, ui: &mut Ui, cmd: &[u8]) -> Option<(Vec<u8>, bool)> {
        let mut b: Vec<u8> = Vec::new();
        let mut unmark = false;
        let mut i = 0;
        while i < cmd.len() {
            if cmd[i] != b'%' || i + 1 >= cmd.len() {
                b.push(cmd[i]);
                i += 1;
                continue;
            }
            i += 1;
            let m = cmd[i];
            let p = self.panel(m);
            let e = p.current();
            match m {
                b'%' => b.push(b'%'),
                b'f' | b'p' | b'F' | b'P' => {
                    if let Some(e) = e {
                        push_quoted(&mut b, &e.name);
                    }
                }
                b'b' | b'x' => {
                    if let Some(e) = e {
                        let n = &e.name;
                        let dot = match n.iter().rposition(|&c| c == b'.') {
                            Some(d) if d > 0 => d,
                            _ => n.len(),
                        };
                        if m == b'x' {
                            if dot < n.len() {
                                b.extend_from_slice(&n[dot + 1..]);
                            }
                        } else {
                            push_quoted(&mut b, &n[..dot]);
                        }
                    }
                }
                b'd' | b'D' => push_quoted(&mut b, &p.path),
                b's' | b'S' => self.add_names(&mut b, m, false),
                b'u' | b'U' | b't' | b'T' => {
                    if m == b'u' || m == b'U' {
                        unmark = true;
                    }
                    self.add_names(&mut b, m, true);
                }
                b'{' => match cmd[i..].iter().position(|&c| c == b'}') {
                    None => b.extend_from_slice(b"%{"),
                    Some(len) => {
                        let mut prompt = cmd[i + 1..i + len].to_vec();
                        prompt.truncate(127);
                        let mut answer = Vec::new();
                        if !ui.dlg_input_box(b"User menu", Some(&prompt), &mut answer, 256, 50) {
                            return None;
                        }
                        b.extend_from_slice(&answer);
                        i += len;
                    }
                },
                _ => {
                    b.push(b'%');
                    b.push(m);
                }
            }
            i += 1;
        }
        Some((b, unmark))
    }
}

/// Is panel p's current entry one of the types in `types`?
fn type_is(p: &Panel, types: &[u8]) -> bool {
    let e = p.current();
    for &t in types {
        let hit = match t {
            b't' => p.nmarked > 0,
            b'r' => matches!(e, Some(e) if sys::s_isreg(e.mode) && e.flags & E_LINK == 0),
            b'd' => matches!(e, Some(e) if e.is_dir()),
            b'l' => matches!(e, Some(e) if e.flags & E_LINK != 0),
            b'x' => matches!(e, Some(e) if e.flags & E_EXEC != 0),
            _ => false,
        };
        if hit {
            return true;
        }
    }
    false
}

// ---- running --------------------------------------------------------------------

/// Show the menu for panel `p` (`other` is the other one) and run the
/// entry chosen. Returns true if a command ran (panels may need a rescan).
pub fn usermenu_run(ui: &mut Ui, p: &mut Panel, other: &mut Panel) -> bool {
    let text = load_menu(&p.path);
    let mut c = Ctx { p, other, shell_patterns: true };
    let entries = c.parse_menu(&text);
    let mut labels: Vec<Vec<u8>> = Vec::new();
    let mut hotkeys: Vec<u8> = Vec::new();
    let mut map: Vec<usize> = Vec::new();
    let mut def = 0;
    for (i, e) in entries.iter().enumerate() {
        if e.visible {
            if e.is_default {
                def = labels.len() as i32;
            }
            labels.push(e.label.clone());
            hotkeys.push(e.hotkey);
            map.push(i);
        }
    }
    if labels.is_empty() {
        ui.dlg_message(b"User menu", false, b"No suitable entries found\nin the user menu");
        return false;
    }

    // dlg_list(), but starting on the '=' default entry
    let mut width = 0;
    for l in labels.iter() {
        if utf8_len(l) > width {
            width = utf8_len(l);
        }
    }
    width += 8;
    if width < 24 {
        width = 24;
    }
    let mut h = labels.len() as i32;
    if h > ui.rows - 6 {
        h = ui.rows - 6;
    }
    let mut d = Dialog::new(b"User menu", h + 4, width, DLG_MENU);
    let w = d.list_box(2, h, labels, hotkeys);
    d.wd[w].pos = def;
    let (r, d) = ui.dlg_run(d);
    if r != 0 {
        return false;
    }
    let i = d.wd[w].pos;
    if i < 0 || i as usize >= map.len() {
        return false;
    }
    let (script, unmark) = match c.expand(ui, &entries[map[i as usize]].cmd) {
        Some(x) => x,
        None => return false,
    };
    if script.is_empty() {
        return false;
    }
    let dir = c.p.path.clone();
    run::run_script(ui, &dir, &script);
    if unmark {
        c.p.unmark_all();
    }
    true
}
