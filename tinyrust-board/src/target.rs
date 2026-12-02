//! The board's target: rp2350-native-linux's ATRANS v3 programs. The cfg
//! fields are those of atrans/thumbv7em-atrans-linux-musleabi.json, the
//! rustc target spec of the same programs (build.rs checks them). The link
//! differs: the board links with its TinyCC `cc`, whose defaults are the
//! ATRANS v3 ones (static, atrans-v3.ld), where rustc on the host uses
//! rust-lld.

use tinyrust::target::{LinkerFlavor, Target};

pub static TARGET: Target<'static> = Target {
    name: "thumbv7em-atrans-linux-musleabi",
    arch: "arm",
    os: "linux",
    env: "musl",
    vendor: "atrans",
    endian: "little",
    pointer_width: 32,
    family: &["unix"],
    linker: "/usr/bin/cc",
    linker_flavor: LinkerFlavor::Cc,
    pre_link_args: &[],
    post_link_args: &[],
};
