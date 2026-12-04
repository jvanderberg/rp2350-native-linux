//! The board binary's link: link-arm.x gives the two segments, with 4 KiB
//! pages instead of lld's 64 KiB so the file has no padding.
//!
//! And a check that src/target.rs agrees with the rustc target spec of the
//! same programs, atrans/thumbv7em-atrans-linux-musleabi.json in the
//! rp2350-native-linux checkout (this crate's parent, else RP2350_LINUX: a
//! copy of the crate elsewhere, as tinyrust's harness/board-port.sh makes):
//! its cfg values, as `rustc --print cfg` gives them, against the static's
//! fields. No spec found is an error.

use std::path::Path;
use std::process::Command;

fn main() {
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=link-arm.x");
    if std::env::var("TARGET").as_deref() == Ok("thumbv7m-none-eabi") {
        println!("cargo:rustc-link-search={dir}");
        println!("cargo:rustc-link-arg-bin=tinyrust=-Tlink-arm.x");
        println!("cargo:rustc-link-arg-bin=tinyrust=-zmax-page-size=4096");
    }
    check_target(Path::new(&dir));
}

/// `field: "value"` (or `field: 32`, `field: &["a", "b"]`) in src/target.rs.
fn field(src: &str, name: &str) -> String {
    let pre = format!("{name}:");
    let line = src
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with(&pre))
        .unwrap_or_else(|| panic!("src/target.rs: no {name}"));
    let v = line[pre.len()..].trim().trim_end_matches(',');
    v.trim_start_matches("&[")
        .trim_end_matches(']')
        .split(',')
        .map(|x| x.trim().trim_matches('"'))
        .collect::<Vec<_>>()
        .join(",")
}

fn check_target(dir: &Path) {
    let rs = dir.join("src/target.rs");
    println!("cargo:rerun-if-changed={}", rs.display());
    let src = std::fs::read_to_string(&rs).unwrap();
    let name = field(&src, "name");
    let file = format!("atrans/{name}.json");
    println!("cargo:rerun-if-env-changed=RP2350_LINUX");
    let repo = std::env::var_os("RP2350_LINUX").map(std::path::PathBuf::from);
    let spec = [Some(dir.join("..")), repo]
        .into_iter()
        .flatten()
        .map(|r| r.join(&file))
        .find(|p| p.exists());
    let Some(spec) = spec else {
        panic!("no {file} beside this crate or in RP2350_LINUX (an rp2350-native-linux checkout): src/target.rs is checked against it");
    };
    println!("cargo:rerun-if-changed={}", spec.display());
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| String::from("rustc"));
    let out = Command::new(&rustc)
        .env("RUSTC_BOOTSTRAP", "1")
        .args(["-Z", "unstable-options", "--print", "cfg", "--target"])
        .arg(&spec)
        .output()
        .unwrap_or_else(|e| panic!("{rustc}: {e}"));
    assert!(
        out.status.success(),
        "rustc --print cfg --target {}: {}",
        spec.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    let cfg = String::from_utf8(out.stdout).unwrap();
    let values = |key: &str| -> String {
        let pre = format!("{key}=\"");
        cfg.lines()
            .filter_map(|l| l.strip_prefix(&pre)?.strip_suffix('"'))
            .collect::<Vec<_>>()
            .join(",")
    };
    let mut bad = Vec::new();
    for (f, key) in [
        ("arch", "target_arch"),
        ("os", "target_os"),
        ("env", "target_env"),
        ("vendor", "target_vendor"),
        ("endian", "target_endian"),
        ("pointer_width", "target_pointer_width"),
        ("family", "target_family"),
    ] {
        let (ours, spec_v) = (field(&src, f), values(key));
        if ours != spec_v {
            bad.push(format!(
                "{f}: src/target.rs has {ours:?}, {} has {key}={spec_v:?}",
                spec.display()
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "src/target.rs disagrees with the target spec:\n  {}",
        bad.join("\n  ")
    );
}
