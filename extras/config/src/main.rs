// SPDX-License-Identifier: MIT
//! Linux & host CLI wrapper around the shared `no_std` `setup-ui` crate.
//!
//! Usage:
//!   config [--file PATH] [--preboot] [--chip rp2350a|rp2350b]
//!
//! On RP2350 Linux, defaults to `/proc/rp2350/config`:
//! - reads the live board config sector directly from flash (or a staged config
//!   waiting for reboot);
//! - Save stages the validated 1024-byte `RPCF` image in kernel RAM;
//! - Save & Reboot (or `reboot`) hands the staged config to the boot stub across
//!   reset so Core 0 commits it cleanly to flash before Core 1 starts.
//!
//! On host machines (or with `--file PATH`), reads and writes a local file for
//! safe UI prototyping.

use std::fs;
use std::io::{self, Read, Write};
use std::os::fd::RawFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use setup_ui::config::{self, Config, Missing};
use setup_ui::platform::{Action, ActionResult, EnvInfo, HomeStatus, Platform, Why};

const PROC_CONFIG: &str = "/proc/rp2350/config";

struct RawTerm {
    fd: RawFd,
    orig: Option<libc::termios>,
    alt_screen: bool,
}

impl RawTerm {
    fn enter(fd: RawFd) -> Self {
        let alt_screen = unsafe { libc::isatty(libc::STDOUT_FILENO) != 0 };
        if alt_screen {
            let _ = io::stdout().write_all(b"\x1b[?1049h");
            let _ = io::stdout().flush();
        }
        let mut orig = unsafe { std::mem::zeroed::<libc::termios>() };
        if unsafe { libc::tcgetattr(fd, &mut orig) } != 0 {
            return Self {
                fd,
                orig: None,
                alt_screen,
            };
        }
        let mut raw = orig;
        unsafe { libc::cfmakeraw(&mut raw) };
        raw.c_cc[libc::VMIN] = 1;
        raw.c_cc[libc::VTIME] = 0;
        let _ = unsafe { libc::tcsetattr(fd, libc::TCSAFLUSH, &raw) };
        Self {
            fd,
            orig: Some(orig),
            alt_screen,
        }
    }

    fn restore(&mut self) {
        if self.alt_screen {
            self.alt_screen = false;
            let _ = io::stdout().write_all(b"\x1b[0m\x1b[?25h\x1b[?1049l");
            let _ = io::stdout().flush();
        }
        if let Some(orig) = self.orig.take() {
            let _ = unsafe { libc::tcsetattr(self.fd, libc::TCSAFLUSH, &orig) };
        }
        unsafe {
            let _ = libc::tcdrain(libc::STDOUT_FILENO);
        }
    }
}

impl Drop for RawTerm {
    fn drop(&mut self) {
        self.restore();
    }
}

struct LinuxPlatform {
    in_fd: RawFd,
    out_fd: RawFd,
    out_buf: Vec<u8>,
    start: Instant,
    file: PathBuf,
    live_kernel: bool,
    preboot_sim: bool,
    staged_in_session: bool,
    pending_reboot: Option<&'static str>,
    last_cr: bool,
}

impl LinuxPlatform {
    fn new(file: PathBuf, live_kernel: bool, preboot_sim: bool) -> Self {
        Self {
            in_fd: libc::STDIN_FILENO,
            out_fd: libc::STDOUT_FILENO,
            out_buf: Vec::with_capacity(8192),
            start: Instant::now(),
            file,
            live_kernel,
            preboot_sim,
            staged_in_session: false,
            pending_reboot: None,
            last_cr: false,
        }
    }
}

impl Platform for LinuxPlatform {
    fn write(&mut self, bytes: &[u8]) {
        self.out_buf.extend_from_slice(bytes);
        if self.out_buf.len() >= 8192 {
            self.flush();
        }
    }

    fn flush(&mut self) {
        let mut off = 0;
        while off < self.out_buf.len() {
            let n = unsafe {
                libc::write(
                    self.out_fd,
                    self.out_buf[off..].as_ptr() as *const libc::c_void,
                    self.out_buf.len() - off,
                )
            };
            if n < 0 {
                if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                break;
            }
            if n == 0 {
                break;
            }
            off += n as usize;
        }
        self.out_buf.clear();
    }

    fn read_byte(&mut self) -> Option<u8> {
        let mut b = 0u8;
        loop {
            let n = unsafe { libc::read(self.in_fd, &mut b as *mut u8 as *mut libc::c_void, 1) };
            if n == 1 {
                if self.last_cr && b == b'\n' {
                    self.last_cr = false;
                    continue;
                }
                self.last_cr = b == b'\r';
                return Some(b);
            }
            if n == 0 {
                return None;
            }
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return None;
        }
    }

    fn wait_byte(&mut self, timeout_ms: u32) -> Option<u8> {
        let deadline = Instant::now() + Duration::from_millis(u64::from(timeout_ms));
        loop {
            let rem = deadline.saturating_duration_since(Instant::now());
            let ms = rem.as_millis().min(libc::c_int::MAX as u128) as libc::c_int;
            let mut pfd = libc::pollfd {
                fd: self.in_fd,
                events: libc::POLLIN,
                revents: 0,
            };
            let r = unsafe { libc::poll(&mut pfd, 1, ms) };
            if r > 0 && (pfd.revents & libc::POLLIN) != 0 {
                return self.read_byte();
            }
            if r < 0
                && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted
                && Instant::now() < deadline
            {
                continue;
            }
            return None;
        }
    }

    fn term_size(&mut self) -> (u16, u16) {
        let mut ws = unsafe { std::mem::zeroed::<libc::winsize>() };
        if unsafe { libc::ioctl(self.out_fd, libc::TIOCGWINSZ, &mut ws) } == 0
            && ws.ws_col >= 40
            && ws.ws_row >= 16
        {
            (ws.ws_col, ws.ws_row)
        } else {
            (80, 24)
        }
    }

    fn fill_random(&mut self, dst: &mut [u8]) {
        if let Ok(mut f) = fs::File::open("/dev/urandom")
            && f.read_exact(dst).is_ok()
        {
            return;
        }
        // Fallback if /dev/urandom is unavailable
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let mut x = nanos
            ^ (self.start.elapsed().as_nanos() as u64)
            ^ (u64::from(std::process::id()) << 32);
        for chunk in dst.chunks_mut(8) {
            x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^= z >> 31;
            chunk.copy_from_slice(&z.to_le_bytes()[..chunk.len()]);
        }
    }

    fn save_config(&mut self, img: &[u8; config::LEN]) -> Result<&'static str, &'static str> {
        if self.live_kernel {
            // Write all 1024 bytes in a single write(2) call as /proc/rp2350/config expects.
            let mut f = fs::OpenOptions::new()
                .write(true)
                .open(&self.file)
                .map_err(|_| "cannot open /proc/rp2350/config (need root?)")?;
            f.write_all(img)
                .map_err(|_| "kernel rejected config image (CRC/format error)")?;
            self.staged_in_session = true;
            Ok("Staged for next reboot. Choose Reboot to flash & apply.")
        } else {
            fs::write(&self.file, img).map_err(|_| "failed to write config file")?;
            Ok("Saved validated config image (CRC-32 OK).")
        }
    }

    fn run_action(
        &mut self,
        act: Action,
        _cfg: &Config,
        msg: &mut [u8],
        msg_len: &mut usize,
    ) -> ActionResult {
        let mut put = |s: &str| {
            let n = s.len().min(msg.len());
            msg[..n].copy_from_slice(&s.as_bytes()[..n]);
            *msg_len = n;
        };
        match act {
            Action::FindPsram if self.preboot_sim => ActionResult::FoundPsram { cs: 47, mb: 16 },
            Action::TestSd if self.preboot_sim => {
                put("Simulated SD OK: 32 GiB SDHC, sector 0 valid.");
                ActionResult::Ok
            }
            Action::TestRadio if self.preboot_sim => {
                put("Simulated Wi-Fi OK: CYW43439 responded on SPI.");
                ActionResult::Ok
            }
            Action::TestI2s if self.preboot_sim => {
                put("Simulated I2S OK: played 1000 Hz tone.");
                ActionResult::Ok
            }
            Action::InitHome if self.preboot_sim => ActionResult::HomeFormatted(HomeStatus::Jffs2),
            Action::Reboot => {
                if self.live_kernel {
                    self.pending_reboot = Some("normal");
                    ActionResult::Exit
                } else {
                    ActionResult::Message("Prototype mode: reboot not executed (use Exit to quit).")
                }
            }
            Action::RebootSetup => {
                if self.live_kernel {
                    self.pending_reboot = Some("config");
                    ActionResult::Exit
                } else {
                    ActionResult::Message("Prototype mode: would run 'reboot config'.")
                }
            }
            _ => ActionResult::Message("Pre-boot only action."),
        }
    }
}

fn detect_gpio_count() -> (&'static str, u8) {
    if let Ok(model) = fs::read_to_string("/proc/device-tree/model")
        && model.contains("RP2350A")
    {
        return ("RP2350A", 30);
    }
    ("RP2350B", 48)
}

fn detect_home_status(preboot: bool) -> HomeStatus {
    if preboot {
        return HomeStatus::Jffs2;
    }
    if let Ok(mounts) = fs::read_to_string("/proc/mounts") {
        for line in mounts.lines() {
            let mut cols = line.split_whitespace();
            let _dev = cols.next();
            let mp = cols.next();
            let fstype = cols.next();
            if mp == Some("/home") {
                return if fstype == Some("jffs2") {
                    HomeStatus::Jffs2
                } else {
                    HomeStatus::Empty
                };
            }
        }
    }
    HomeStatus::Unknown
}

fn main() {
    let mut file_override: Option<PathBuf> = None;
    let mut preboot = false;
    let mut chip_override: Option<(&'static str, u8)> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--file" | "-f" => {
                let Some(p) = args.next() else {
                    eprintln!("config: {arg} requires a path argument");
                    std::process::exit(2);
                };
                file_override = Some(PathBuf::from(p));
            }
            "--preboot" => preboot = true,
            "--chip" => {
                let Some(c) = args.next() else {
                    eprintln!("config: --chip requires 'rp2350a' or 'rp2350b'");
                    std::process::exit(2);
                };
                if c.eq_ignore_ascii_case("rp2350a") {
                    chip_override = Some(("RP2350A", 30));
                } else if c.eq_ignore_ascii_case("rp2350b") {
                    chip_override = Some(("RP2350B", 48));
                } else {
                    eprintln!("config: invalid --chip '{c}' (expected 'rp2350a' or 'rp2350b')");
                    std::process::exit(2);
                }
            }
            "--help" | "-h" => {
                println!(
                    "RP2350 Native Linux Config\n\
                     Usage: config [--file PATH] [--preboot] [--chip rp2350a|rp2350b]\n\
                     Default: /proc/rp2350/config on RP2350 Linux, else /tmp/rp2350-config.bin"
                );
                return;
            }
            other => {
                eprintln!("unknown option: {other} (try --help)");
                std::process::exit(2);
            }
        }
    }

    let (file, live_kernel) = match file_override {
        Some(p) => {
            let live = p == Path::new(PROC_CONFIG)
                || fs::canonicalize(&p).ok().as_deref() == Some(Path::new(PROC_CONFIG));
            (p, live)
        }
        None if Path::new(PROC_CONFIG).exists() && !preboot => (PathBuf::from(PROC_CONFIG), true),
        None => (PathBuf::from("/tmp/rp2350-config.bin"), false),
    };

    let (chip_name, gpio_count) = chip_override.unwrap_or_else(detect_gpio_count);

    let (initial, saved, why) = match fs::read(&file) {
        Ok(raw) => match Config::decode(&raw, gpio_count) {
            Ok(c) => (
                c,
                Some(c),
                if preboot { Why::Requested } else { Why::Linux },
            ),
            Err(Missing::Empty) => (Config::DEFAULT, None, Why::Empty),
            Err(Missing::Legacy) => (Config::defaults_from_legacy(&raw), None, Why::Legacy),
            Err(Missing::Invalid) => (Config::DEFAULT, None, Why::Invalid),
        },
        Err(e) if !live_kernel && e.kind() == io::ErrorKind::NotFound => {
            (Config::DEFAULT, None, Why::Empty)
        }
        Err(e) => {
            eprintln!("config: cannot read {}: {e}", file.display());
            if live_kernel && e.kind() == io::ErrorKind::PermissionDenied {
                eprintln!("config: root privileges are required to read/write {PROC_CONFIG}");
            }
            std::process::exit(1);
        }
    };

    let env = EnvInfo {
        chip_name,
        gpio_count,
        cur_cpu_khz: 336_000,
        preboot,
        home_status: detect_home_status(preboot),
        mode_tag: if preboot { "PRE-BOOT" } else { "LINUX" },
    };

    let mut raw_term = RawTerm::enter(libc::STDIN_FILENO);

    let mut plat = LinuxPlatform::new(file, live_kernel, preboot);
    let _ = setup_ui::run(&mut plat, initial, saved, env, why);

    // Leave alternate screen, reset colors, show cursor, restore cooked termios,
    // and drain stdout BEFORE printing goodbye messages or triggering reboot
    // (otherwise Dropbear/SSH can drop the connection with the local terminal
    // still in raw mode or with stale attributes).
    raw_term.restore();

    if let Some(target) = plat.pending_reboot {
        if target == "config" {
            if let Err(e) = fs::write("/proc/rp2350/next_boot", b"config\n") {
                eprintln!(
                    "config: failed to request pre-boot config via /proc/rp2350/next_boot: {e}"
                );
                std::process::exit(1);
            }
            if plat.staged_in_session {
                println!("Staged config will be flashed before pre-boot setup opens.");
            }
            println!("Rebooting into pre-boot config setup...");
            println!("Attach to the USB serial console once the board resets:");
            println!("  macOS:  screen /dev/cu.usbmodemnative1 115200");
            println!("  Linux:  screen /dev/ttyACM0 115200");
            println!("(Detach from screen with Ctrl-A, then K, then Y.)");
        } else {
            // Clear any previously armed next_boot request so normal reboot boots Linux.
            let _ = fs::write("/proc/rp2350/next_boot", b"normal\n");
            if plat.staged_in_session {
                println!("Staged config will be flashed on reset.");
                println!("Rebooting into new settings...");
            } else {
                println!("Rebooting...");
            }
        }
        let _ = io::stdout().flush();
        unsafe {
            let _ = libc::tcdrain(libc::STDOUT_FILENO);
        }
        // Give SSH / Dropbear a moment to transmit the restored terminal state
        // and message, then trigger a 1-second delayed reboot detached from our
        // PTY so config exits cleanly back to the shell first. Ignore SIGHUP so
        // the child survives the SSH PTY closing (SIG_IGN persists across exec).
        thread::sleep(Duration::from_millis(200));
        unsafe {
            libc::signal(libc::SIGHUP, libc::SIG_IGN);
        }
        let spawned = Command::new("/sbin/reboot")
            .args(["-d", "1"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if spawned.is_err()
            && let Err(e) = Command::new("/sbin/reboot").status()
        {
            eprintln!("config: failed to run /sbin/reboot: {e}");
            std::process::exit(1);
        }
    } else if plat.live_kernel && plat.staged_in_session {
        println!("Config is staged in kernel memory.");
        println!(
            "Run 'reboot' to flash and apply, or 'reboot config' to enter pre-boot config setup."
        );
        let _ = io::stdout().flush();
    }
}

/// No MMU on the RP2350: `mprotect` is ENOSYS, and std's stack-overflow guard
/// pages can't exist anyway. Succeed and do nothing (same as `xserver`).
#[cfg(all(target_os = "linux", target_arch = "arm", target_env = "musl"))]
#[unsafe(no_mangle)]
pub extern "C" fn mprotect(_addr: *mut u8, _len: usize, _prot: i32) -> i32 {
    0
}
