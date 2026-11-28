//! Source positions and diagnostics, shared by every pass.
//! Owner: the coordinator. Change it only by agreement (rsc/README.md).

use alloc::string::String;

/// A source file, numbered in the order the driver loads them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileId(pub u32);

/// A byte range [lo, hi) in one file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    pub file: FileId,
    pub lo: u32,
    pub hi: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
    Note,
}

/// One diagnostic. `code` is rustc's error code where one applies
/// ("E0382"), so the differential tests can compare codes, not wording.
#[derive(Clone, Debug)]
pub struct Diag {
    pub level: Level,
    pub code: Option<&'static str>,
    pub msg: String,
    pub span: Span,
}
