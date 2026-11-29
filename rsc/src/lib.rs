//! rsc: a compiler for a subset of Rust that runs on the board
//! (docs/rust-compiler-plan.md). The library is `no_std` + `alloc` so that
//! the same code runs on the board and on the host; everything that
//! touches the operating system goes through [`sys::Sys`].

#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod borrowck;
pub mod codegen;
pub mod diag;
pub mod ir;
pub mod meta;
pub mod driver;
pub mod sema;
pub mod sys;
pub mod syntax;
pub mod ty;
pub mod util;
