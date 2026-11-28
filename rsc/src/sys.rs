//! The operating system interface. The board implementation uses raw ARM
//! EABI system calls (as claude-remote/src/sys.rs does); the host one uses
//! std. Owner: the infra workstream (rsc/README.md).

use alloc::string::String;
use alloc::vec::Vec;

/// An errno-style failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Errno(pub i32);

pub trait Sys {
    fn read_file(&mut self, path: &str) -> Result<Vec<u8>, Errno>;
    fn write_file(&mut self, path: &str, data: &[u8]) -> Result<(), Errno>;
    fn stderr(&mut self, s: &str);
    fn getenv(&mut self, name: &str) -> Option<String>;
    /// Run a program (the linker) and wait for it: its exit status.
    fn spawn_wait(&mut self, argv: &[&str], env: &[(&str, &str)]) -> Result<i32, Errno>;
}
