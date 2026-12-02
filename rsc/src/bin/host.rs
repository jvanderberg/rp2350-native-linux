//! rsc-host: the driver on the host, on std, for tests and the
//! differential harness (rsc/harness/). The same driver as the board's
//! `rsc` (src/driver.rs). Owner: the infra workstream.

use rsc::driver;
use rsc::sys::{Errno, FileAt, Sys, EIO};
use std::io::Write;

struct HostSys;

/// An open file read at offsets.
struct HostFile(std::fs::File, u64);

impl FileAt for HostFile {
    fn len(&mut self) -> u64 {
        self.1
    }

    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<(), Errno> {
        use std::os::unix::fs::FileExt;
        self.0.read_exact_at(buf, off).map_err(errno)
    }
}

fn errno(e: std::io::Error) -> Errno {
    Errno(e.raw_os_error().unwrap_or(EIO.0))
}

impl Sys for HostSys {
    fn open_at(&mut self, path: &str) -> Result<Box<dyn FileAt>, Errno> {
        let f = std::fs::File::open(path).map_err(errno)?;
        let n = f.metadata().map_err(errno)?.len();
        Ok(Box::new(HostFile(f, n)))
    }

    fn read_file(&mut self, path: &str) -> Result<Vec<u8>, Errno> {
        std::fs::read(path).map_err(errno)
    }

    fn write_file(&mut self, path: &str, data: &[u8]) -> Result<(), Errno> {
        std::fs::write(path, data).map_err(errno)
    }

    fn remove_file(&mut self, path: &str) -> Result<(), Errno> {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(errno(e)),
            _ => Ok(()),
        }
    }

    fn stdout(&mut self, s: &[u8]) {
        let _ = std::io::stdout().write_all(s);
    }

    fn stderr(&mut self, s: &str) {
        let _ = std::io::stderr().write_all(s.as_bytes());
    }

    fn getenv(&mut self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }

    fn spawn_wait(&mut self, argv: &[&str], env: &[(&str, &str)]) -> Result<i32, Errno> {
        let (prog, args) = argv.split_first().ok_or(rsc::sys::EINVAL)?;
        let mut cmd = std::process::Command::new(prog);
        cmd.args(args);
        for (k, v) in env {
            cmd.env(k, v);
        }
        let st = cmd.status().map_err(errno)?;
        if let Some(c) = st.code() {
            return Ok(c);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            if let Some(sig) = st.signal() {
                return Ok(128 + sig);
            }
        }
        Ok(255)
    }

    fn peak_kib(&mut self) -> u32 {
        0
    }

    fn now_us(&mut self) -> u64 {
        use std::sync::OnceLock;
        static T0: OnceLock<std::time::Instant> = OnceLock::new();
        T0.get_or_init(std::time::Instant::now).elapsed().as_micros() as u64
    }

    fn heap_stats(&mut self) -> Option<(usize, usize)> {
        None
    }

    fn exe_path(&mut self) -> Option<String> {
        std::env::current_exe().ok()?.to_str().map(String::from)
    }

    fn mkdir(&mut self, path: &str) -> Result<(), Errno> {
        match std::fs::create_dir(path) {
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => Err(errno(e)),
            _ => Ok(()),
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let st = driver::run(&mut HostSys, &args);
    let _ = std::io::stdout().flush();
    std::process::exit(st);
}
