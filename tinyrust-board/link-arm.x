/* tinyrust as an ATRANS v3 program on rp2350-native-linux (docs/atrans.md), as
 * claude-remote/link-arm.x: a static executable in two windows.
 *   data window 0x11000000: the stack (64 KiB: tinyrust used at most 44 KiB on
 *     any test program, armrun -atrans, and the parser's MAX_DEPTH keeps
 *     nesting within it) below the ELF
 *     headers, .data and .bss; the heap (mmap) after them at run time
 *   text window 0x11C00000: code and constants, read-only, shared by every
 *     process running the binary (budget 768 KiB, plan 6.1)
 * The data segment comes first in the file so that it can hold the headers
 * (AT_PHDR then points into memory the program has, under qemu-user too). */
OUTPUT_ARCH(arm)
ENTRY(_start)
/* tinyrust::sys::stack_check stops with an error (tinyrust_stack_full)
 * when sp is below this: the stack's bottom plus a 12 KiB reserve */
__tinyrust_stack_limit = 0x11003000;
PHDRS {
  data PT_LOAD FILEHDR PHDRS FLAGS(6);
  text PT_LOAD FLAGS(5);
}
SECTIONS {
  . = 0x11010000 + SIZEOF_HEADERS;
  .data : { *(.data .data.*) } :data
  .bss (NOLOAD) : ALIGN(16) { *(.bss .bss.* COMMON) } :data
  . = 0x11C00000;
  .text : { KEEP(*(.text._start)) *(.text .text.*) } :text
  .rodata : { *(.rodata .rodata.*) } :text
  /DISCARD/ : { *(.ARM.exidx*) *(.ARM.extab*) *(.comment) }
}
