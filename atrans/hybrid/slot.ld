/* SPDX-License-Identifier: MIT */
ENTRY(_start)
PHDRS {
    text PT_LOAD FLAGS(5);
    slot PT_LOAD FLAGS(0x10000006);
}
SECTIONS {
    .text 0x11c00000 : { KEEP(*(.entry)) *(.text*) *(.rodata*) } :text
    .ARM.exidx : { *(.ARM.exidx*) } :text
    .forbidden : { *(.data*) *(.bss*) *(COMMON) *(.got*) *(.tdata*) *(.tbss*) }
    ASSERT(SIZEOF(.forbidden) == 0, "use the private r9 page for mutable state")
    .slot 0x11004000 (NOLOAD) : { . += 4096; } :slot
}
