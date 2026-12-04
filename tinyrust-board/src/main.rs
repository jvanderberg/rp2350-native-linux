//! tinyrust on the board: an ATRANS v3 program for rp2350-native-linux
//! (thumbv7m-none-eabi, link-arm.x), on raw system calls, as
//! claude-remote/ is:
//!
//!   cargo build --release --target thumbv7m-none-eabi --bin tinyrust
//!
//! The compiler is the `tinyrust` crate (the submodule beside this one),
//! with its `small` and `stack-limit` features; this crate gives it the
//! board's system calls (arm.rs), allocator (heap.rs), entry and target.

#![no_std]
#![no_main]

extern crate alloc;

mod arm;
mod heap;
mod target;

use alloc::vec::Vec;
use core::arch::global_asm;
use tinyrust::driver;

// The kernel enters with sp at argc (the Linux ELF ABI); `start` gets it
// in r0, with sp 16-aligned for the calls below.
global_asm!(
    r#"
.section .text._start,"ax"
.globl _start
.type _start,%function
.thumb_func
_start:
    mov r0, sp
    bic r1, r0, #15
    mov sp, r1
    bl start
1:  b 1b
"#
);

/// An internal compiler error: the location, without core::fmt. After the
/// kernel refused memory (alloc's error handler panics), an out-of-memory
/// error instead (G230).
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    let mut o = driver::Out::new();
    let n = heap::failed();
    if n != 0 {
        o.s("tinyrust: error: out of memory: the kernel gave no ")
            .u(n as u64 / 1024)
            .s(" KiB more (")
            .u(heap::stats().0 as u64 / 1024)
            .s(" KiB in use)\n");
        let _ = arm::write_all(2, &o.0);
        arm::exit(driver::EXIT_ERROR)
    }
    o.s("tinyrust: internal compiler error");
    if let Some(l) = info.location() {
        o.s(" at ")
            .s(l.file())
            .s(":")
            .u(l.line() as u64)
            .s(":")
            .u(l.column() as u64);
    }
    o.s("\n");
    let _ = arm::write_all(2, &o.0);
    arm::exit(101)
}

/// The stack is nearly full (`tinyrust::sys::stack_check`): an error, not a
/// fault.
#[unsafe(no_mangle)]
fn tinyrust_stack_full() -> ! {
    let _ = arm::write_all(
        2,
        b"tinyrust: error: nesting too deep: the board's 64 KiB stack is full\n",
    );
    arm::exit(driver::EXIT_ERROR)
}

#[unsafe(no_mangle)]
extern "C" fn start(sp: *const usize) -> ! {
    let argc = unsafe { *sp };
    let argv = unsafe { sp.add(1) as *const *const u8 };
    let envp = unsafe { argv.add(argc + 1) };
    let mut args: Vec<&str> = Vec::with_capacity(argc);
    for i in 1..argc {
        let p = unsafe { *argv.add(i) };
        let mut n = 0;
        while unsafe { *p.add(n) } != 0 {
            n += 1;
        }
        let b = unsafe { core::slice::from_raw_parts(p, n) };
        match core::str::from_utf8(b) {
            Ok(s) => args.push(s),
            Err(_) => {
                let _ = arm::write_all(2, b"tinyrust: error: an argument is not valid UTF-8\n");
                arm::exit(driver::EXIT_USAGE);
            }
        }
    }
    let mut sys = arm::ArmSys { envp };
    let st = driver::run(&mut sys, &target::TARGET, &args);
    arm::exit(st)
}
