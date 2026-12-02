//! run.rs - running other programs (viewer, editor, typed commands).
//!
//! The screen is handed back to the terminal (normal screen, cooked mode)
//! while the child runs, then retaken with a full repaint. Output of
//! commands stays on the normal screen, where Ctrl-O shows it again.
//!
//! std::process::Command is out of tinyrust's scope, so this is fork, execvp
//! and waitpid from the C library, as in the C version.

use crate::os;
use crate::screen::Ui;
use crate::sys;
use crate::util::cat;

/// Wait for one key press on the normal screen, then swallow the rest of
/// its escape sequence (if any).
fn wait_key() {
    let mut saved = vec![0u8; os::TERMIOS_SIZE + 64];
    if unsafe { os::tcgetattr(0, saved.as_mut_ptr()) } != 0 {
        return;
    }
    let mut t = saved.clone();
    os::make_cbreak(&mut t);
    unsafe { os::tcsetattr(0, os::TCSANOW, t.as_ptr()) };
    let mut buf = [0u8; 32];
    if unsafe { os::read(0, buf.as_mut_ptr(), 1) } == 1 {
        loop {
            let mut pfd = [0u8, 0, 0, 0, 1, 0, 0, 0];
            if unsafe { os::poll(pfd.as_mut_ptr(), 1, 50) } <= 0 {
                break;
            }
            if unsafe { os::read(0, buf.as_mut_ptr(), 32) } <= 0 {
                break;
            }
        }
    }
    unsafe { os::tcsetattr(0, os::TCSANOW, saved.as_ptr()) };
}

fn say(s: &[u8]) {
    let _ = sys::write_all(1, s);
}

fn press_any_key() {
    say(b"\nPress any key to continue...");
    wait_key();
    say(b"\n");
}

/// fork + exec + wait. While the child runs we ignore ^C and ^\ (they are
/// meant for the child); the child gets the default handlers back.
fn spawn(dir: &[u8], argv: &[Vec<u8>]) {
    let old_int = unsafe { os::signal(os::SIGINT, 1) };
    let old_quit = unsafe { os::signal(os::SIGQUIT, 1) };

    // Everything the child needs is made before the fork.
    let cdir = sys::cstr(dir);
    let cargs: Vec<Vec<u8>> = argv.iter().map(|a| sys::cstr(a)).collect();
    let mut ptrs: Vec<*const u8> = cargs.iter().map(|a| a.as_ptr()).collect();
    ptrs.push(std::ptr::null());

    let pid = unsafe { os::fork() };
    if pid == 0 {
        unsafe {
            os::signal(os::SIGINT, 0);
            os::signal(os::SIGQUIT, 0);
            os::signal(os::SIGPIPE, 0);
            if os::chdir(cdir.as_ptr()) != 0 {
                let e = sys::errno();
                let msg = cat(&[b"cd ", dir, b": ", &sys::strerror(e), b"\n"]);
                let _ = sys::write_all(2, &msg);
                os::_exit(126);
            }
            os::execvp(ptrs[0], ptrs.as_ptr());
            let e = sys::errno();
            let msg = cat(&[&argv[0], b": ", &sys::strerror(e), b"\n"]);
            let _ = sys::write_all(2, &msg);
            os::_exit(127);
        }
    }
    if pid < 0 {
        let msg = cat(&[b"fork: ", &sys::strerror(sys::errno()), b"\n"]);
        let _ = sys::write_all(2, &msg);
    } else {
        let mut status = 0i32;
        while unsafe { os::waitpid(pid, &mut status, 0) } < 0 && sys::errno() == os::EINTR {}
    }
    unsafe {
        os::signal(os::SIGINT, old_int);
        os::signal(os::SIGQUIT, old_quit);
    }
}

fn sh(script: &[u8]) -> Vec<Vec<u8>> {
    vec![b"/bin/sh".to_vec(), b"-c".to_vec(), script.to_vec()]
}

/// Run argv[0] with arguments in directory `dir`. With `pause`, wait for
/// a key afterwards so the output can be read.
pub fn run_argv(ui: &mut Ui, dir: &[u8], argv: &[Vec<u8>], pause: bool) {
    ui.suspend();
    spawn(dir, argv);
    if pause {
        press_any_key();
    }
    ui.resume();
}

/// Run a shell command line in `dir`, echoing it like a shell would, and
/// wait for a key afterwards.
pub fn run_command(ui: &mut Ui, dir: &[u8], cmd: &[u8]) {
    ui.suspend();
    let prompt: &[u8] = if sys::geteuid() == 0 { b"# " } else { b"$ " };
    say(&cat(&[prompt, cmd, b"\n"]));
    spawn(dir, &sh(cmd));
    press_any_key();
    ui.resume();
}

/// Run a (possibly multi-line) shell script in `dir` without echoing it,
/// and wait for a key afterwards. Used by the user menu.
pub fn run_script(ui: &mut Ui, dir: &[u8], script: &[u8]) {
    ui.suspend();
    spawn(dir, &sh(script));
    press_any_key();
    ui.resume();
}

/// Open `file` (in `dir`) with the program named by environment variable
/// `var` ("PAGER", "EDITOR"), or `fallback` if it is unset. The variable
/// may include arguments, e.g. EDITOR="nano -w".
pub fn run_with(ui: &mut Ui, dir: &[u8], var: &str, fallback: &str, file: &[u8]) {
    let prog = match std::env::var(var) {
        Ok(p) if !p.is_empty() => p,
        _ => fallback.to_string(),
    };
    // Let the shell split "$PROG" into program + options; the file name
    // is passed as $1 so it needs no quoting.
    let script = format!("exec {} \"$1\"", prog);
    let argv = vec![b"/bin/sh".to_vec(), b"-c".to_vec(), script.into_bytes(), b"sh".to_vec(), file.to_vec()];
    run_argv(ui, dir, &argv, false);
}

/// Ctrl-O: show the normal screen (command output) until a key is hit.
pub fn run_show_output(ui: &mut Ui) {
    ui.suspend();
    wait_key();
    ui.resume();
}
