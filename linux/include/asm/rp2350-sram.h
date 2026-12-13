/* SPDX-License-Identifier: GPL-2.0 */
/*
 * The SRAM the kernel image leaves free (drivers/rp2350/rp2350-sram.c):
 * user tasks' kernel stacks, and the SRAM text of an ATRANS program.
 */
#ifndef __ASM_RP2350_SRAM_H
#define __ASM_RP2350_SRAM_H

#include <linux/types.h>

/*
 * SRAM text: an ATRANS program may link its hottest code here, in a
 * read-only PT_LOAD of its own (docs/atrans.md). Fixed addresses, an ABI:
 * atrans/busybox-atrans.sh links busybox-atrans-sram's at the same place.
 */
#ifdef CONFIG_RP2350_GLASS_UTEXT
#define RP2350_SRAM_UTEXT	0x20029000UL
#define RP2350_SRAM_UTEXT_END	0x2003d000UL	/* the Glass area */
#else
#define RP2350_SRAM_UTEXT	0x20058000UL
#define RP2350_SRAM_UTEXT_END	0x20068000UL	/* the I/O area */
#endif

bool rp2350_sram_stack(const void *p);
void *rp2350_sram_stack_alloc(void);
void rp2350_sram_stack_free(void *p);

#ifdef CONFIG_RP2350_SRAM_UTEXT
bool rp2350_sram_utext_ok(void);
#else
static inline bool rp2350_sram_utext_ok(void)
{
	return false;
}
#endif

#endif
