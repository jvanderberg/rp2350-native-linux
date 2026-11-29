//! Host-only helpers for the codegen tests: finding the GNU ARM tools,
//! scratch directories, and a minimal ELF reader for their output.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

/// The path of an `arm-none-eabi-*` tool, or None (the test then skips).
pub fn tool(name: &str) -> Option<PathBuf> {
    let full = format!("arm-none-eabi-{}", name);
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    dirs.push("/opt/homebrew/bin".into());
    dirs.push("/usr/local/bin".into());
    dirs.into_iter().map(|d| d.join(&full)).find(|p| p.is_file())
}

/// Print why a test is skipped and return true when `as` is missing.
pub fn skip_without(name: &str) -> bool {
    if tool(name).is_none() {
        eprintln!("SKIP: arm-none-eabi-{} not found (PATH, /opt/homebrew/bin)", name);
        return true;
    }
    false
}

/// A fresh scratch directory for one test.
pub fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rsc-codegen-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Assemble `src` for ARMv7-M Thumb: the object file, or gas's stderr.
pub fn gas(dir: &PathBuf, name: &str, src: &str) -> Result<Vec<u8>, String> {
    let s = dir.join(format!("{}.s", name));
    let o = dir.join(format!("{}.o", name));
    let mut text = String::from("\t.syntax unified\n\t.thumb\n\t.text\n");
    text.push_str(src);
    text.push('\n');
    std::fs::write(&s, text).unwrap();
    let out = Command::new(tool("as").unwrap())
        .args(["-mthumb", "-march=armv7-m", "-o"])
        .arg(&o)
        .arg(&s)
        .output()
        .unwrap();
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    Ok(std::fs::read(&o).unwrap())
}

/// Run a tool on a file: its stdout.
pub fn run(name: &str, args: &[&str], file: &PathBuf) -> String {
    let out = Command::new(tool(name).unwrap()).args(args).arg(file).output().unwrap();
    assert!(
        out.status.success(),
        "{} failed: {}",
        name,
        String::from_utf8_lossy(&out.stderr)
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.trim().is_empty(), "{} warned: {}", name, err);
    String::from_utf8_lossy(&out.stdout).into_owned()
}

pub struct Elf<'a> {
    pub data: &'a [u8],
    pub secs: Vec<(String, u32, u32, u32, u32, u32)>, // name, type, offset, size, link, info
}

fn u16_at(d: &[u8], o: usize) -> u32 {
    u16::from_le_bytes([d[o], d[o + 1]]) as u32
}

fn u32_at(d: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
}

fn cstr(d: &[u8], o: usize) -> String {
    let e = d[o..].iter().position(|&b| b == 0).unwrap();
    String::from_utf8_lossy(&d[o..o + e]).into_owned()
}

impl<'a> Elf<'a> {
    pub fn parse(data: &'a [u8]) -> Elf<'a> {
        let shoff = u32_at(data, 32) as usize;
        let shnum = u16_at(data, 48) as usize;
        let shstrndx = u16_at(data, 50) as usize;
        let hdr = |i: usize| {
            let b = shoff + i * 40;
            (0..10).map(|k| u32_at(data, b + k * 4)).collect::<Vec<_>>()
        };
        let strs = hdr(shstrndx)[4] as usize;
        let secs = (0..shnum)
            .map(|i| {
                let h = hdr(i);
                (cstr(data, strs + h[0] as usize), h[1], h[4], h[5], h[6], h[7])
            })
            .collect();
        Elf { data, secs }
    }

    pub fn section(&self, name: &str) -> &'a [u8] {
        let s = self.secs.iter().find(|s| s.0 == name).unwrap();
        &self.data[s.2 as usize..(s.2 + s.3) as usize]
    }

    /// A symbol's section index and st_info (binding << 4 | type).
    pub fn sym_info(&self, name: &str) -> Option<(u32, u8)> {
        let st = self.secs.iter().find(|s| s.1 == 2).unwrap();
        let strs = self.secs[st.4 as usize].2 as usize;
        (0..st.3 as usize / 16).map(|k| st.2 as usize + k * 16).find(|&b| cstr(self.data, strs + u32_at(self.data, b) as usize) == name).map(|b| (u16_at(self.data, b + 14), self.data[b + 12]))
    }

    /// Symbols: name -> (value, section index).
    pub fn symbols(&self) -> HashMap<String, (u32, u32)> {
        let st = self.secs.iter().find(|s| s.1 == 2).unwrap();
        let strs = self.secs[st.4 as usize].2 as usize;
        let mut m = HashMap::new();
        for k in 0..st.3 as usize / 16 {
            let b = st.2 as usize + k * 16;
            let name = cstr(self.data, strs + u32_at(self.data, b) as usize);
            m.insert(name, (u32_at(self.data, b + 4), u16_at(self.data, b + 14)));
        }
        m
    }
}
