ENTRY(start)
SECTIONS {
    .data 0 : { *(.data*) }
    .bss (NOLOAD) : { *(.bss*) *(COMMON) }
    ASSERT(. <= 4096, "r9 globals exceed ADDW immediate range")
    .text 0x11c00000 : { KEEP(*(.entry)) *(.text*) *(.rodata*) }
    ASSERT(start == 0x11c00000, "unexpected entry")
    ASSERT(SIZEOF(.text) <= 4096, "shared text exceeds one page")
}
