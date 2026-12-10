// SPDX-License-Identifier: MIT
//! unarc: extract ZIP, ARJ and LHA archives, also with a DOS program in
//! front (a self-extractor, or an installer that is one), as old game
//! downloads come.
//!
//!     unarc [-l] [-d DIR] ARCHIVE [NAME...]
//!
//! It finds the archive in the file itself: a ZIP by its central
//! directory at the end, else the first ARJ or LHA header whose checksum
//! is right. NAMEs pick entries, ignoring case: a whole path, or the file
//! name alone; without NAMEs everything is extracted. Files are
//! overwritten. Every file's CRC is checked.

mod arj;
mod find;
mod lha;
mod zip;

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: unarc [-l] [-d DIR] ARCHIVE [NAME...]
  extract a ZIP, ARJ or LHA archive (also behind a DOS self-extractor)
  -l      list the entries instead
  -d DIR  extract into DIR (default: the current directory)
  NAME    only these entries, ignoring case: a path or a file name";

/// What to do, and which entries.
pub struct Job {
    list: bool,
    dir: PathBuf,
    names: Vec<(String, bool)>, // asked for (lower case), and found
    count: u64,
    bytes: u64,
}

impl Job {
    /// Whether the entry stored as `name` is wanted.
    pub fn wants(&mut self, name: &str) -> bool {
        if self.names.is_empty() {
            return true;
        }
        let path = name.replace('\\', "/").to_lowercase();
        let base = path.rsplit('/').next().unwrap_or("").to_string();
        let mut hit = false;
        for (n, found) in &mut self.names {
            if *n == path || (!n.contains('/') && *n == base) {
                *found = true;
                hit = true;
            }
        }
        hit
    }

    /// An entry in a listing.
    pub fn listed(&mut self, name: &str, size: u64) {
        println!("{size:>10}  {name}");
        self.count += 1;
        self.bytes += size;
    }

    /// Where the entry stored as `name` goes, its directories made; an
    /// error for a name that would leave the directory.
    pub fn place(&self, name: &str) -> io::Result<PathBuf> {
        let rel = safe_path(name).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, format!("unsafe name {name:?}"))
        })?;
        let path = self.dir.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        Ok(path)
    }

    /// A directory entry, made.
    pub fn directory(&self, name: &str) -> io::Result<()> {
        match safe_path(name) {
            Some(rel) => fs::create_dir_all(self.dir.join(rel)),
            None => Ok(()), // "/" or "." alone: nothing to make
        }
    }

    /// A file extracted: `size` bytes to `path`.
    pub fn extracted(&mut self, path: &Path, size: u64) {
        println!("{size:>10}  {}", path.display());
        self.count += 1;
        self.bytes += size;
    }
}

/// `name` as a relative path that stays inside the directory: DOS and
/// Unix separators, no root or drive, no `..`. None if nothing is left.
fn safe_path(name: &str) -> Option<PathBuf> {
    let mut p = PathBuf::new();
    for part in name.split(['/', '\\']) {
        let part = match part.split_once(':') {
            Some((_, rest)) if p.as_os_str().is_empty() => rest, // C:
            _ => part,
        };
        match Path::new(part).components().next() {
            None | Some(Component::CurDir) => {}
            Some(Component::Normal(c)) if Path::new(part).components().count() == 1 => p.push(c),
            _ => return None, // "..", or a root
        }
    }
    if p.as_os_str().is_empty() {
        None
    } else {
        Some(p)
    }
}

/// Write all of `r` to a new file at `path`; its size.
pub fn write_file(path: &Path, r: &mut impl io::Read) -> io::Result<u64> {
    let mut f = io::BufWriter::new(File::create(path)?);
    let n = io::copy(r, &mut f)?;
    f.flush()?;
    Ok(n)
}

fn run(args: &[String]) -> Result<(), String> {
    let mut job = Job {
        list: false,
        dir: PathBuf::from("."),
        names: Vec::new(),
        count: 0,
        bytes: 0,
    };
    let mut archive = None;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "-l" if archive.is_none() => job.list = true,
            "-d" if archive.is_none() => {
                i += 1;
                job.dir = PathBuf::from(args.get(i).ok_or(USAGE)?);
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            _ if a.starts_with('-') && archive.is_none() => return Err(USAGE.into()),
            _ if archive.is_none() => archive = Some(a.clone()),
            _ => job.names.push((a.replace('\\', "/").to_lowercase(), false)),
        }
        i += 1;
    }
    let archive = archive.ok_or(USAGE)?;
    let mut file = File::open(&archive).map_err(|e| format!("{archive}: {e}"))?;
    let kind = find::find(&mut file).map_err(|e| format!("{archive}: {e}"))?;
    let what = match kind {
        Some(find::Kind::Zip(z)) => zip::extract(file, z, &mut job),
        Some(find::Kind::Arj(at)) => arj::extract(file, at, &mut job),
        Some(find::Kind::Lha(at)) => lha::extract(file, at, &mut job),
        None => return Err(format!("{archive}: no ZIP, ARJ or LHA archive in it")),
    };
    what.map_err(|e| format!("{archive}: {e}"))?;
    let missing: Vec<&str> = job
        .names
        .iter()
        .filter(|(_, f)| !*f)
        .map(|(n, _)| n.as_str())
        .collect();
    println!(
        "{:>10}  {} {}",
        job.bytes,
        job.count,
        if job.count == 1 { "file" } else { "files" }
    );
    if !missing.is_empty() {
        return Err(format!("{archive}: not in it: {}", missing.join(" ")));
    }
    Ok(())
}

/// On the board's nommu Linux `mprotect` fails with ENOSYS, and std's
/// startup (`stack_overflow::init`) panics when it can't make the guard
/// page of the alternate signal stack. Override musl's `mprotect` as a
/// no-op so startup succeeds (as xweb and the X server do).
#[cfg(all(target_os = "linux", target_env = "musl", target_arch = "arm"))]
#[no_mangle]
pub extern "C" fn mprotect(_addr: *mut u8, _len: usize, _prot: i32) -> i32 {
    0
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("unarc: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_inside() {
        assert_eq!(safe_path("A/B.TXT"), Some(PathBuf::from("A/B.TXT")));
        assert_eq!(
            safe_path("DOOM\\DOOM1.WAD"),
            Some(PathBuf::from("DOOM/DOOM1.WAD"))
        );
        assert_eq!(safe_path("C:\\GAMES\\X"), Some(PathBuf::from("GAMES/X")));
        assert_eq!(safe_path("/etc/passwd"), Some(PathBuf::from("etc/passwd")));
        assert_eq!(safe_path("./a//b"), Some(PathBuf::from("a/b")));
        assert_eq!(safe_path("../x"), None);
        assert_eq!(safe_path("a/../../x"), None);
        assert_eq!(safe_path("/"), None);
    }

    #[test]
    fn names_ignore_case() {
        let mut job = Job {
            list: false,
            dir: PathBuf::new(),
            names: vec![
                ("doom1.wad".into(), false),
                ("docs/readme.txt".into(), false),
            ],
            count: 0,
            bytes: 0,
        };
        assert!(job.wants("DOOM\\DOOM1.WAD"));
        assert!(job.wants("DOCS/README.TXT"));
        assert!(!job.wants("README.TXT"));
        assert!(job.names.iter().all(|(_, f)| *f));
    }
}
