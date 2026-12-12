/* SPDX-License-Identifier: MIT */
ENTRY(_start)
PHDRS {
    text PT_LOAD FLAGS(5);
    slot PT_LOAD FLAGS(0x30000006);
}
SECTIONS {
    .text 0x11c00000 : { KEEP(*(.entry)) *(.text*) } :text
    .rodata : { *(.rodata*) } :text
    .ARM.exidx : { *(.ARM.exidx*) } :text
    .fixups ALIGN(4) : { __fixups = .; LONG(0) . += 8192; } :text
    .got 0x11010000 : { *(.got.plt) *(.got) } :slot
    .data : { *(.data*) } :slot
    .bss (NOLOAD) : { *(.bss*) *(COMMON) } :slot
    .unsupported : { *(.tdata*) *(.tbss*) *(.init_array*) *(.fini_array*) }
    ASSERT(SIZEOF(.unsupported) == 0, "no user TLS or constructors")
}
