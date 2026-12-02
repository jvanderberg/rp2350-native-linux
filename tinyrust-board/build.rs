//! The board binary's link (src/bin/tinyrust/, an ATRANS v3 program): link-arm.x
//! gives the two segments, with 4 KiB pages instead of lld's 64 KiB so the
//! file has no padding. Owner: the infra workstream.
//!
//! And for every build, `OUT_DIR/build_id.rs`: `BUILD_ID`, a 64-bit FNV-1a
//! hash of tinyrust's sources (`src/`) and std-lite's (`std/*.rs`), which
//! `.rmeta` files and libstd.a carry (docs/m5-rmeta.md section 4;
//! workstream F).

use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=link-arm.x");
    if std::env::var("TARGET").as_deref() == Ok("thumbv7m-none-eabi") {
        let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-link-search={dir}");
        println!("cargo:rustc-link-arg-bin=tinyrust=-Tlink-arm.x");
        println!("cargo:rustc-link-arg-bin=tinyrust=-zmax-page-size=4096");
    }
    build_id();
}

/// Every `.rs` file under `dir` (recursively when `deep`), sorted.
fn sources(dir: &Path, deep: bool, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            if deep {
                sources(&p, deep, out);
            }
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

fn build_id() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    // (a directory: cargo reruns this when anything under it changes)
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=std");
    let mut files = Vec::new();
    sources(&root.join("src"), true, &mut files);
    // std/host/ is rustc's shims, never read by tinyrust
    sources(&root.join("std"), false, &mut files);
    files.sort();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: &[u8]| {
        for &x in b {
            h = (h ^ x as u64).wrapping_mul(0x100_0000_01b3);
        }
    };
    for f in &files {
        let rel = f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        let text = std::fs::read(f).unwrap();
        eat(rel.as_bytes());
        eat(&(text.len() as u64).to_le_bytes());
        eat(&text);
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("build_id.rs");
    let s = format!(
        "/// FNV-1a of src/ and std/*.rs (build.rs).\npub const BUILD_ID: u64 = {h:#018x};\n\
         /// `rs_std_` and BUILD_ID in hex: std.o's symbol (codegen::lower::CgOpts::lib).\n\
         pub const STD_ID_SYMBOL: &str = \"rs_std_{h:016x}\";\n\
         /// `tinyrust --version`: the package version and BUILD_ID.\n\
         pub const VERSION: &str = \"tinyrust {v} (a Rust subset, milestone 6; build {h:016x})\";\n",
        v = std::env::var("CARGO_PKG_VERSION").unwrap()
    );
    if std::fs::read_to_string(&out).ok().as_deref() != Some(s.as_str()) {
        std::fs::write(&out, s).unwrap();
    }
}
