//! The board binary's link (src/bin/rsc/, an ATRANS v3 program): link-arm.x
//! gives the two segments, with 4 KiB pages instead of lld's 64 KiB so the
//! file has no padding. Nothing for host builds. Owner: the infra workstream.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=link-arm.x");
    if std::env::var("TARGET").as_deref() == Ok("thumbv7m-none-eabi") {
        let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-link-search={dir}");
        println!("cargo:rustc-link-arg-bin=rsc=-Tlink-arm.x");
        println!("cargo:rustc-link-arg-bin=rsc=-zmax-page-size=4096");
    }
}
