/* With CONFIG_RP2350_GLASS_UTEXT the 80 KiB before the Glass area
 * can hold one program's read-only code. Keep the cold opcode handlers
 * in the regular text window along with the big dispatch table. */
.sram.text 0x20029000 : {
    *(.text.hot .text.hot.*)
    *(.text.mac_* .text.cpu_* .text.m68k* .text.via_* .text.umac_*)
    *(.text.unlikely.mac_check_ram* .text.unlikely.mac_fill_ram* .text.unlikely.mac_clear_run*)
}
ASSERT(. <= 0x2003d000, "Mac code overlaps Glass")
. = 0x11C00000;
