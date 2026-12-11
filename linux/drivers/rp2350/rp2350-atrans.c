// SPDX-License-Identifier: GPL-2.0
/*
 * RP2350 per-process address spaces through QMI address translation.
 * See docs/qmi-atrans.md for the hardware behaviour this relies on,
 * and docs/atrans.md for the model and the ABI ("ATRANS v2").
 *
 * An "ATRANS process" is a static ELF whose PT_LOADs all lie in the 4 MiB
 * window at ATRANS_WINDOW (0x11000000). It owns one physically contiguous
 * PSRAM block, shown at the window while it runs (ATRANS4: BASE = the
 * block, SIZE = its length, so the block always covers [window, window +
 * size)). Window layout:
 *
 *   0x11000000 .. stack_top       stack, grows down (stack_top = the lowest
 *                                 PT_LOAD p_vaddr, 0x11020000 by default)
 *   stack_top .. start_brk        image (text, data, bss)
 *   start_brk .. brk              heap
 *   .. block top                  mmap pages, highest free run first
 *   block top .. 0x11400000       not backed: MemManage (MPU) -> SIGSEGV
 *
 * The block grows on demand (brk, mmap) up to the whole window: a bigger
 * block is allocated, what is in use is copied into it, ATRANS4 is
 * repointed and the old block is freed. Window addresses never change.
 * It shrinks in place when a good part of its top is free again.
 *
 * - switch_mm: when a different ATRANS process runs, clean + invalidate the
 *   XIP cache (one pass, cleans issued at the top of the maintenance
 *   window: a low-address set/way clean rewrites line tags) and point
 *   ATRANS4 and MPU region 0 at its block. Other processes leave the window
 *   alone and run with the MPU off.
 * - fork: a new block for the child, filled with what the parent uses (the
 *   stack from sp up, image to brk, mmapped pages) by copying the window
 *   (the parent is current) to the child's block through the uncached,
 *   untranslated alias.
 * - exit: write back (if loaded), unmap, free.
 *
 * Cache rules (the XIP cache is virtually tagged, write-back): lines tagged
 * with window addresses only ever belong to the loaded block (every ATRANS4
 * change is preceded by a full clean + invalidate), so an unloaded block can
 * be read and written through the uncached alias. A block newly taken from
 * the page allocator may still have dirty lines under its kernel address
 * (kva) from its last kernel use: the cache is flushed before the block is
 * written any other way. Pool memory has none (the pool flushes when it
 * takes pages, swap I/O flushes after it), so pool blocks skip that flush.
 * Apart from swap I/O, the kernel never touches a block through its kva:
 * new memory (brk, mmap, text, fork and growth copies, pool moves) is
 * written through the uncached alias, which streams sequential stores in
 * QMI bursts where the cached window would read every line first.
 *
 * Kernel RAM is the same PSRAM through ATRANS5/6 at CONFIG_DRAM_BASE (boot
 * stub: device offset 0 there), so a block's device offset is
 * kva - CONFIG_DRAM_BASE.
 */
#include <linux/binfmts.h>
#include <linux/cred.h>
#include <linux/elf.h>
#include <linux/file.h>
#include <linux/fs.h>
#include <linux/init.h>
#include <linux/io.h>
#include <linux/mm.h>
#include <linux/mman.h>
#include <linux/moduleparam.h>
#include <linux/personality.h>
#include <linux/proc_fs.h>
#include <linux/random.h>
#include <linux/sched/mm.h>
#include <linux/sched/signal.h>
#include <linux/sched/task_stack.h>
#include <linux/swap.h>
#include <linux/seq_file.h>
#include <linux/slab.h>
#include <linux/uaccess.h>
#include <linux/workqueue.h>
#include <asm/mmu_context.h>
#include <asm/rp2350-atrans.h>
#include <asm/rp2350-sram.h>
#include <asm/thread_notify.h>
#include "rp2350-atrans-internal.h"

static LIST_HEAD(texts);
static DEFINE_MUTEX(text_lock);

/*
 * SRAM text (rp2350-sram.c): a v3 program may also link read-only code at
 * RP2350_SRAM_UTEXT, its hottest functions, which then run from SRAM
 * instead of through the XIP cache. There is one such region, so one such
 * text at a time: utext is the text whose code is there, under text_lock,
 * and the region is free again once that text's last user is gone. An exec
 * that fills it holds utext_mutex, so the same program exec'd twice at once
 * fills it once.
 */
static struct atrans_text *utext;
static DEFINE_MUTEX(utext_mutex);

unsigned long loaded;			/* kva of the block ATRANS4 maps, 0: none */
static unsigned long loaded_text;	/* kva of the text block ATRANS7 maps */

static inline unsigned long mm_tsize(struct mm_struct *mm)
{
	struct rp2350_atrans_mm *a = mm ? mm->context.atrans : NULL;

	return a && a->text ? a->text->size : 0;
}

/* the size of mm's SRAM text (from RP2350_SRAM_UTEXT), 0: none */
static inline unsigned long mm_hsize(struct mm_struct *mm)
{
	struct rp2350_atrans_mm *a = mm ? mm->context.atrans : NULL;

	return a && a->text && a->text->hot_end ? a->text->hot_end - RP2350_SRAM_UTEXT : 0;
}

static struct {
	unsigned long switches, switch_cycles, switch_max;
	unsigned long forks, fork_cycles, fork_max, fork_bytes;
	unsigned long grows, grow_cycles, grow_max, grow_bytes, shrinks, grows_inplace;
	unsigned long execs, exits, live, live_bytes, nomem, drops, reserve, gaveup, lowres;
	unsigned long mmaps, munmaps, mremaps, badsp;
	unsigned long texts, text_bytes, text_loads, text_hits, text_evicts, text_reloads;
	unsigned long ofs_execs, ofs_switches, ofs_fixes, ofs_winfixes, ofs_decfixes, ofs_decfails, ofs_moves, ofs_flushes;
} st;

/*
 * Offset processes (docs/offset-processes.md, rp2350-atrans-internal.h).
 * ofs_mode: 1, a program carrying an offset table runs as an offset
 * process; 0, as an ATRANS one with r9 = 0 (the same binary either way).
 * /sys/module/rp2350_atrans/parameters/ofs_mode, read at exec.
 */
static int ofs_mode = 1;
module_param(ofs_mode, int, 0644);

/* testing: writing N moves every process block in the pool N times
 * (atrans_pool_shake); reading gives the moves the last write made */
static int shake_moved;

static int shake_set(const char *val, const struct kernel_param *kp)
{
	int n, i, ret = kstrtoint(val, 0, &n);

	if (ret)
		return ret;
	shake_moved = 0;
	for (i = 0; i < n && i < 1000; i++)
		shake_moved += atrans_pool_shake(i & 1);
	return 0;
}

static const struct kernel_param_ops shake_ops = {
	.set = shake_set,
	.get = param_get_int,
};
module_param_cb(shake, &shake_ops, &shake_moved, 0644);

/* what turns current's window addresses into kernel addresses in the user
 * accessors (asm/uaccess.h, patched by apply.sh): kva - ATRANS_WINDOW for
 * an offset process, 0 otherwise */
unsigned long rp2350_ofs_delta;
EXPORT_SYMBOL(rp2350_ofs_delta);

static void ofs_fix_regs(struct pt_regs *regs, struct mm_struct *mm);

static inline u32 cycles(void)
{
	return readl_relaxed(DWT_CYCCNT);
}

/*
 * Clean (high address) and invalidate every set/way. Interrupts off. On
 * every switch between ATRANS processes: unrolled by 8 lines, the two
 * bases in registers and the offsets immediates, so the loop is stores
 * (clean, then invalidate, line by line, as before) and little else.
 */
void xip_flush_all(void)
{
	volatile u8 *hi = (volatile u8 *)(XIP_MAINT + XIP_SETWAY_HI + 1);
	volatile u8 *lo = (volatile u8 *)XIP_MAINT;
	volatile u8 *end = lo + XIP_CACHE;

	BUILD_BUG_ON(XIP_CACHE % (8 * XIP_LINE));
	for (; lo < end; lo += 8 * XIP_LINE, hi += 8 * XIP_LINE) {
#define XF(i)	do { hi[(i) * XIP_LINE] = 0; lo[(i) * XIP_LINE] = 0; } while (0)
		XF(0); XF(1); XF(2); XF(3); XF(4); XF(5); XF(6); XF(7);
#undef XF
	}
	dsb(sy);
}

/*
 * M33 MPU (PMSAv8, Secure instance: nothing here switches to Non-secure).
 * While an ATRANS process is current the MPU is on with PRIVDEFENA, so the
 * kernel keeps the default map, and user mode reaches only:
 *   region 0: [window + 32, window + block size), read/write
 *   region 1: [window, window + 32), read-only: the thread pointer word
 *   region 2: [text window, + text block size), read-only and executable
 *             (v3 programs; disabled for v2 ones)
 *   region 3: [RP2350_SRAM_UTEXT, + its size), read-only and executable:
 *             the program's SRAM text, if it has one (disabled otherwise)
 * Everything else (kernel RAM, MMIO, SRAM, flash, the window past the
 * block) faults as MemManage -> SIGSEGV. Other processes run with the MPU
 * off, as stock nommu. The regions are non-shareable like the default
 * map's Code region, so LDREX/STREX keep using the local monitor (PSRAM has
 * no global one). PMSAv8 has no "kernel RW, user RO" encoding, so the
 * kernel writes the thread pointer word with the MPU briefly off.
 */
#define M33_MPU_CTRL	((void __iomem *)0xe000ed94)
#define M33_MPU_RNR	((void __iomem *)0xe000ed98)
#define M33_MPU_RBAR	((void __iomem *)0xe000ed9c)
#define M33_MPU_RLAR	((void __iomem *)0xe000eda0)
#define M33_MPU_MAIR0	((void __iomem *)0xe000edc0)
#define M33_MPU_ENABLE	BIT(0)
#define M33_MPU_PRIVDEFENA	BIT(2)
#define RBAR_AP_RW_ANY	(1 << 1)	/* SH 0, XN 0 */
#define RBAR_AP_RO_ANY	(3 << 1)
#define RLAR_EN		BIT(0)		/* AttrIndx 0 */
#define MAIR_NORMAL_WT	0xaa		/* as the default map's Code region */

static unsigned long mpu_size;		/* size of the window the MPU allows, 0: MPU off */
static unsigned long mpu_tsize;		/* size of the text region allowed */
static unsigned long mpu_hsize;		/* size of the SRAM text region allowed */
/* where regions 0-1 and 2 start: the windows, or an offset process's
 * block and text (their kvas); region 1 as last written */
static unsigned long mpu_base = ATRANS_WINDOW, mpu_tbase = ATRANS_TEXT, mpu_r1 = ATRANS_TP;

/* MPU for mm (NULL or not ATRANS: off). Interrupts off. */
void mpu_confine(struct mm_struct *mm)
{
	unsigned long size = mm && mm->context.atrans_kva ? mm->context.atrans_size : 0;
	unsigned long tsize = size ? mm_tsize(mm) : 0;
	unsigned long hsize = size ? mm_hsize(mm) : 0;
	bool ofs = size && mm_ofs(mm);
	unsigned long base = ofs ? mm->context.atrans_kva : ATRANS_WINDOW;
	unsigned long tbase = ofs && tsize ? mm->context.atrans->text->kva : ATRANS_TEXT;

	rp2350_atrans_dev_mpu(size ? mm : NULL);	/* device ranges, regions 5-7 */
	if (size == mpu_size && tsize == mpu_tsize && hsize == mpu_hsize && base == mpu_base &&
	    tbase == mpu_tbase)
		return;
	writel_relaxed(0, M33_MPU_CTRL);
	if (size) {
		writel_relaxed(0, M33_MPU_RNR);
		writel_relaxed((base + ATRANS_TPSIZE) | RBAR_AP_RW_ANY, M33_MPU_RBAR);
		writel_relaxed(((base + size - 1) & ~0x1fUL) | RLAR_EN, M33_MPU_RLAR);
		if (base != mpu_r1) {
			/* the thread pointer word, read-only */
			writel_relaxed(1, M33_MPU_RNR);
			writel_relaxed(base | RBAR_AP_RO_ANY, M33_MPU_RBAR);
			writel_relaxed(((base + ATRANS_TPSIZE - 1) & ~0x1fUL) | RLAR_EN, M33_MPU_RLAR);
			mpu_r1 = base;
		}
		writel_relaxed(2, M33_MPU_RNR);
		writel_relaxed(tbase | RBAR_AP_RO_ANY, M33_MPU_RBAR);
		writel_relaxed(tsize ? ((tbase + tsize - 1) & ~0x1fUL) | RLAR_EN : 0, M33_MPU_RLAR);
		writel_relaxed(3, M33_MPU_RNR);
		writel_relaxed(RP2350_SRAM_UTEXT | RBAR_AP_RO_ANY, M33_MPU_RBAR);
		writel_relaxed(hsize ? ((RP2350_SRAM_UTEXT + hsize - 1) & ~0x1fUL) | RLAR_EN : 0,
			       M33_MPU_RLAR);
		writel_relaxed(M33_MPU_PRIVDEFENA | M33_MPU_ENABLE, M33_MPU_CTRL);
	}
	dsb(sy);
	isb();
	mpu_size = size;
	mpu_tsize = tsize;
	mpu_hsize = hsize;
	mpu_base = base;
	mpu_tbase = tbase;
}

/* Point ATRANS4 (and, for the current process, the MPU) at a block. The
 * caller has flushed the XIP cache; interrupts off. */
void atrans_map(unsigned long kva, unsigned long size)
{
	u32 v = kva ? (size >> 12) << 16 | ((kva - CONFIG_DRAM_BASE) >> 12) : 0;

	writel_relaxed(v, QMI_ATRANS4);
	readl_relaxed(QMI_ATRANS4);
	loaded = kva;
}

/*
 * Point ATRANS7 at mm's text block (or nothing). Only right after a full
 * cache flush, which always comes with a data window change: text lines are
 * never dirty, but lines of the previous text must not hit. Interrupts off.
 */
void text_map(struct mm_struct *mm)
{
	struct rp2350_atrans_mm *a = mm ? mm->context.atrans : NULL;
	struct atrans_text *t = a ? a->text : NULL;
	u32 v = t && t->kva ? (t->size >> 12) << 16 | ((t->kva - CONFIG_DRAM_BASE) >> 12) : 0;

	if ((t ? t->kva : 0) == loaded_text)
		return;
	writel_relaxed(v, QMI_ATRANS7);
	readl_relaxed(QMI_ATRANS7);
	loaded_text = t ? t->kva : 0;
}

/*
 * Thread pointer fast path: the current thread's TLS pointer (set_tls,
 * CLONE_SETTLS) is kept in the word at ATRANS_TP, which user mode can read
 * but not write, so __aeabi_read_tp can be "mov r0, #0x11000000; ldr r0,
 * [r0]". It is rewritten whenever an ATRANS thread is switched in and on
 * set_tls. The get_tls syscall keeps working. Interrupts off, the window
 * shows current's block.
 */
static void tp_store_at(unsigned long a, unsigned long tp)
{
	if (mpu_size) {
		writel_relaxed(0, M33_MPU_CTRL);
		dsb(sy);
		isb();
	}
	*(volatile unsigned long *)a = tp;
	if (mpu_size) {
		writel_relaxed(M33_MPU_PRIVDEFENA | M33_MPU_ENABLE, M33_MPU_CTRL);
		dsb(sy);
		isb();
	}
}

void tp_store(unsigned long tp)
{
	tp_store_at(ATRANS_TP, tp);
}

void rp2350_atrans_set_tls(unsigned long tp)
{
	struct mm_struct *mm = current->mm;
	unsigned long flags;

	if (!mm || !mm->context.atrans_kva)
		return;
	local_irq_save(flags);
	/* an offset process's word is at its block's kva, not in the window */
	tp_store_at(mm_ofs(mm) ? mm->context.atrans_kva : ATRANS_TP, tp);
	local_irq_restore(flags);
}

/*
 * A fault while stacking onto a bad user sp (mach-rp2350/fault.c): the task
 * is killed, but the exception return may still pop a frame from PSP before
 * PendSV gets to run, and with the MPU on, user mode can only read the
 * window: a frame in kernel memory then faults again (MUNSTKERR), forever.
 * So put a harmless frame in the read-only granule at ATRANS_TP (the thread
 * pointer stays in its r0 slot) and return its address for PSP; 0 when the
 * MPU is off (then any frame address is readable). Interrupts off.
 */
unsigned long rp2350_atrans_stkerr_frame(void)
{
	struct mm_struct *mm = current->mm;
	unsigned long tpa = mm_ofs(mm) ? mm->context.atrans_kva : ATRANS_TP;
	volatile unsigned long *f = (volatile unsigned long *)tpa;
	int i;

	if (!mpu_size || !mm || !mm->context.atrans_kva ||
	    (!mm_ofs(mm) && mm->context.atrans_kva != loaded))
		return 0;
	writel_relaxed(0, M33_MPU_CTRL);
	dsb(sy);
	isb();
	for (i = 1; i < 7; i++)
		f[i] = 0;
	f[7] = 0x01000000;		/* xPSR: Thumb */
	writel_relaxed(M33_MPU_PRIVDEFENA | M33_MPU_ENABLE, M33_MPU_CTRL);
	dsb(sy);
	isb();
	return tpa;
}

static int atrans_thread_notify(struct notifier_block *nb, unsigned long cmd, void *t)
{
	struct thread_info *ti = t;
	struct mm_struct *mm;

	if (cmd != THREAD_NOTIFY_SWITCH)
		return NOTIFY_DONE;
	/* THREAD_INFO_IN_TASK; switch_mm has already loaded the block */
	mm = container_of(ti, struct task_struct, thread_info)->mm;
	if (mm && mm->context.atrans_kva && mm_ofs(mm)) {
		/* its registers, if its block moved since it last ran */
		ofs_fix_regs(task_pt_regs(container_of(ti, struct task_struct, thread_info)), mm);
		tp_store_at(mm->context.atrans_kva, ti->tp_value[0]);
	} else if (mm && mm->context.atrans_kva && mm->context.atrans_kva == loaded) {
		tp_store(ti->tp_value[0]);
	}
	return NOTIFY_DONE;
}

static struct notifier_block atrans_thread_nb = {
	.notifier_call = atrans_thread_notify,
};

void rp2350_atrans_switch(struct mm_struct *next)
{
	unsigned long flags, kva = next ? next->context.atrans_kva : 0;
	u32 c0, c;

	local_irq_save(flags);
	if (mm_ofs(next)) {
		/* an offset process: nothing to map, nothing to flush; the
		 * user accessors add its base (0 while it is swapped out:
		 * they find no block, rp2350_atrans_gone) */
		rp2350_ofs_delta = kva ? kva - ATRANS_WINDOW : 0;
		mpu_confine(kva ? next : NULL);
		st.ofs_switches++;
		local_irq_restore(flags);
		return;
	}
	rp2350_ofs_delta = 0;
	if (!kva) {
		if (next && next->context.atrans && loaded) {
			/* swapped out: it swaps in when it first touches
			 * its memory or returns to user mode; show nothing
			 * meanwhile */
			xip_flush_all();
			atrans_map(0, 0);
		}
		mpu_confine(NULL);
		local_irq_restore(flags);
		return;
	}
	if (kva != loaded) {
		/* one flush covers both windows; ATRANS7 is only rewritten
		 * when the program differs */
		c0 = cycles();
		xip_flush_all();
		atrans_map(kva, next->context.atrans_size);
		text_map(next);
		c = cycles() - c0;
		st.switches++;
		st.switch_cycles += c;
		if (c > st.switch_max)
			st.switch_max = c;
	}
	mpu_confine(next);
	local_irq_restore(flags);
}

/* ---- offset processes: registers ------------------------------------------------ */

/*
 * The registers that hold absolute block addresses at pc, found from the
 * code ahead of it (offset-rewrite.py, "absolute registers"). In offset
 * code a load or store whose base is not sp, pc or r9 is only ever made
 * through an absolute register, sub.w rX, rX, r9 only ever turns one back
 * into an offset, add rX, r9 and add.w rX, rY, r9 only ever make one, adr
 * only ever loads a text address (which ofs_rebase leaves), and no
 * register is absolute (and live) at a call, a return, or a label reached
 * other than by a branch. A register's state at a point is the same
 * whichever way the code got there, so the first of those met for it on
 * any path forward from pc says what it holds.
 *
 * The walk follows branches: fall through first, a conditional branch's
 * target pushed for later (last pushed, first taken), a point already
 * walked with a register open not walked again for it. offset-rewrite.py
 * (dec_walk) runs the same walk with the same limits on everything it
 * writes, and keeps a register relative wherever this walk wouldn't find
 * it absolute: change the two together.
 */
#define OFS_DEC_BUDGET	512	/* instructions (not it, nop) */
#define OFS_DEC_STACK	16	/* pending branch targets */
#define OFS_DEC_SEEN	32	/* (pc, registers walked) */
#define OFS_DEC_ALL	0x5dffu	/* r0-r8, r10-r12, lr */

struct ofs_walk {
	const u16 *p;
	u32 open;
};

static u32 ofs_visit(struct ofs_walk *seen, int *nseen, const u16 *p, u32 open)
{
	int i;

	for (i = 0; i < *nseen; i++) {
		if (seen[i].p == p) {
			u32 o = open & ~seen[i].open;

			seen[i].open |= open;
			return o;
		}
	}
	if (*nseen < OFS_DEC_SEEN) {
		seen[*nseen].p = p;
		seen[(*nseen)++].open = open;
	}
	return open;
}

static long ofs_sext(u32 v, int bits)
{
	return (long)(v << (32 - bits)) >> (32 - bits);
}

static u32 ofs_decode(const struct atrans_text *t, unsigned long pc, u32 xpsr)
{
	const u16 *lo = (const u16 *)t->kva, *end = (const u16 *)(t->kva + t->size);
	struct ofs_walk stack[OFS_DEC_STACK], seen[OFS_DEC_SEEN];
	int nstack = 0, nseen = 0, budget = OFS_DEC_BUDGET;
	u32 found = 0;
	/* stopped inside an IT block (whose branch is encoded unconditional):
	 * the instructions left in it, from ITSTATE (xPSR[15:10], [26:25]) */
	u32 it = ((xpsr >> 8) & 0xfc) | ((xpsr >> 25) & 3);
	unsigned int it0 = (it & 0xf) ? 4 - __ffs(it & 0xf) : 0;

	if (pc < t->kva || pc >= t->kva + t->size)
		return 0;
	stack[nstack].p = (const u16 *)(pc & ~1UL);
	stack[nstack++].open = OFS_DEC_ALL;
	while (nstack) {
		const u16 *p = stack[--nstack].p;
		u32 open = ofs_visit(seen, &nseen, p, stack[nstack].open & ~found);
		unsigned int itn = it0;

		it0 = 0;

		while (open) {
			const u16 *ia = p, *tgt = NULL;
			unsigned int rn = 16, rel = 16;
			bool cond = false, stop = false, count = true;
			u16 a, b;

			if (p < lo || p >= end)
				goto fail;
			a = *p;
			cond = itn > 0;
			if (itn)
				itn--;
			if (a >= 0xe800) {			/* 32-bit */
				if (p + 1 >= end)
					goto fail;
				b = p[1];
				p += 2;
				if ((a & 0xfe00) == 0xe800) {	/* ldm/stm, ldrd/strd, ldrex, tbb */
					if ((a & 0xfff0) == 0xe8d0 && (b & 0xffe0) == 0xf000)
						stop = true;	/* tbb/tbh */
					else if (!(a & 0x40) && (a & 0x10) && (b & 0x8000))
						stop = true;	/* ldm {.., pc} */
					else
						rn = a & 0xf;
				} else if ((a & 0xfe00) == 0xea00) {	/* data processing, shifted register */
					unsigned int op = (a >> 5) & 0xf, rd = (b >> 8) & 0xf;

					if (!(a & 0x10) && (b & 0x70f0) == 0 && (b & 0xf) == 9) {
						if (op == 8)		/* add.w rX, rY, r9 */
							rel = rd;
						else if (op == 13 && rd == (a & 0xf))
							rn = rd;	/* sub.w rX, rX, r9 */
					}
				} else if (a >= 0xf000 && a < 0xf800 && (b & 0x8000)) {
					u32 s = (a >> 10) & 1, j1 = (b >> 13) & 1, j2 = (b >> 11) & 1;

					if (b & 0x4000) {
						stop = true;		/* bl, blx */
					} else if (b & 0x1000) {	/* b.w */
						u32 i1 = !(j1 ^ s), i2 = !(j2 ^ s);

						tgt = (const u16 *)((unsigned long)ia + 4 +
							ofs_sext(s << 24 | i1 << 23 | i2 << 22 |
								 (a & 0x3ff) << 12 | (b & 0x7ff) << 1, 25));
					} else if (((a >> 6) & 0xf) < 14) {	/* b<c>.w */
						tgt = (const u16 *)((unsigned long)ia + 4 +
							ofs_sext(s << 20 | j2 << 19 | j1 << 18 |
								 (a & 0x3f) << 12 | (b & 0x7ff) << 1, 21));
						cond = true;
					} else if (a == 0xf3af && b == 0x8000) {
						count = false;		/* nop.w */
					}
				} else if ((a & 0xfe00) == 0xf800) {	/* single loads and stores */
					if ((a & 0x10) && (b >> 12) == 15) {
						if (((a >> 5) & 3) == 2)
							stop = true;	/* ldr pc (pld, pli: nothing) */
					} else {
						rn = a & 0xf;
					}
				} else if ((a & 0xfbff) == 0xf20f || (a & 0xfbff) == 0xf2af) {
					rel = (b >> 8) & 0xf;	/* adr.w: a text address */
				}
			} else {
				p++;
				if ((a & 0xf800) == 0xa000) {		/* adr: a text address */
					rel = (a >> 8) & 7;
				} else if (a >= 0x5000 && a < 0x9000) {	/* ldr/str register, immediate */
					rn = (a >> 3) & 7;
				} else if ((a & 0xf000) == 0xc000) {	/* ldm/stm */
					rn = (a >> 8) & 7;
				} else if ((a & 0xfc00) == 0x4400) {	/* high registers, bx, blx */
					unsigned int op = (a >> 8) & 3, rd = (a & 7) | ((a >> 4) & 8);

					if (op == 3 || (op != 1 && rd == 15))
						stop = true;
					else if (op == 0 && ((a >> 3) & 0xf) == 9)
						rel = rd;		/* add rX, r9 */
				} else if ((a & 0xf000) == 0xd000) {
					if (((a >> 8) & 0xf) >= 14) {
						stop = true;		/* udf, svc */
					} else {			/* b<c> */
						tgt = (const u16 *)((unsigned long)ia + 4 + ofs_sext((a & 0xff) << 1, 9));
						cond = true;
					}
				} else if ((a & 0xf800) == 0xe000) {	/* b */
					tgt = (const u16 *)((unsigned long)ia + 4 + ofs_sext((a & 0x7ff) << 1, 12));
				} else if ((a & 0xf500) == 0xb100) {	/* cbz, cbnz */
					tgt = (const u16 *)((unsigned long)ia + 4 + (((a >> 9) & 1) << 6 | ((a >> 3) & 0x1f) << 1));
					cond = true;
				} else if ((a & 0xff00) == 0xbd00 || (a & 0xff00) == 0xbe00) {
					stop = true;			/* pop {.., pc}, bkpt */
				} else if ((a & 0xff00) == 0xbf00) {
					if (a & 0xf) {			/* it */
						itn = 4 - __ffs(a & 0xf);
						count = false;
					} else if (a == 0xbf00) {
						count = false;		/* nop */
					}
				}
			}
			if (count && --budget < 0)
				goto fail;
			if (rn < 16 && (open & BIT(rn)))
				found |= BIT(rn);
			if (rn < 16)
				open &= ~BIT(rn);
			if (rel < 16)
				open &= ~BIT(rel);
			open &= ~found;
			if (stop)
				break;
			if (tgt) {
				if (!cond) {
					p = tgt;
					open = ofs_visit(seen, &nseen, p, open);
					continue;
				}
				if (nstack >= OFS_DEC_STACK)
					goto fail;
				stack[nstack].p = tgt;
				stack[nstack++].open = open;
			}
		}
	}
	return found;
fail:
	st.ofs_decfails++;
	return found;
}

/*
 * Rebase registers saved relative to a block that has since moved by d:
 * sp and r9 always, and the registers that hold absolute addresses if the
 * task stopped where some do: the windows .offset_abs lists (an ldrex
 * base, sp set from an offset), else what ofs_decode finds. Window
 * addresses are link-time text addresses: pc less the text's displacement.
 * A value inside the text block is the address of a constant there (adr)
 * and stays.
 */
static void ofs_rebase(struct pt_regs *regs, struct mm_struct *mm, long d)
{
	struct atrans_text *t = mm->context.atrans->text;
	u32 mask = 0;
	unsigned int i;

	regs->ARM_sp += d;
	regs->ARM_r9 += d;
	if (t && t->ofs && t->kva) {
		const u32 *w = t->ofs_tab + t->ofs_nsites;
		u32 pc = regs->ARM_pc - (t->kva - ATRANS_TEXT);
		unsigned int lo = 0, hi = t->ofs_nwins;

		/* the last window starting at or below pc (sorted, disjoint) */
		while (lo < hi) {
			unsigned int mid = (lo + hi) / 2;

			if (w[mid * 3] <= pc)
				lo = mid + 1;
			else
				hi = mid;
		}
		if (lo && pc < w[(lo - 1) * 3 + 1]) {
			mask = w[(lo - 1) * 3 + 2];
			st.ofs_winfixes++;
		} else {
			mask = ofs_decode(t, regs->ARM_pc, regs->ARM_cpsr);
			if (mask)
				st.ofs_decfixes++;
		}
	}
	for (i = 0; i < 15; i++)
		if (mask & BIT(i) && i != 9 && i != 13 && regs->uregs[i] - t->kva >= t->size)
			regs->uregs[i] += d;
	st.ofs_fixes++;
}

/* A task's saved registers onto its block's current base: they are
 * relative to the base in their r9 (nothing in user mode writes r9). */
static void ofs_fix_regs(struct pt_regs *regs, struct mm_struct *mm)
{
	unsigned long kva = mm->context.atrans_kva;
	long d = (long)(kva - ATRANS_WINDOW) - (long)regs->ARM_r9;

	if (kva && d)
		ofs_rebase(regs, mm, d);
}

/*
 * current (an offset process) after its block moved, grew, or came back
 * from swap, or when the kernel is about to touch its block: the MPU
 * regions, the thread pointer word, the user accessors' base and its
 * registers. Takes care of interrupts itself.
 */
void ofs_load(struct mm_struct *mm)
{
	unsigned long flags, kva = mm->context.atrans_kva;

	local_irq_save(flags);
	rp2350_ofs_delta = kva ? kva - ATRANS_WINDOW : 0;
	mpu_confine(mm);
	if (kva) {
		tp_store_at(kva, current_thread_info()->tp_value[0]);
		ofs_fix_regs(current_pt_regs(), mm);
	}
	local_irq_restore(flags);
}

/* copy_thread (arch/arm/kernel/process.c, patched): a fork child has its
 * parent's registers, relative to the parent's block */
void rp2350_ofs_child(struct task_struct *p, struct pt_regs *regs)
{
	if (mm_ofs(p->mm))
		ofs_fix_regs(regs, p->mm);
}

/* ...and clone's new stack, which arrives as an offset */
unsigned long rp2350_ofs_user_sp(struct mm_struct *mm, unsigned long sp)
{
	if (mm_ofs(mm) && mm->context.atrans_kva && sp - ATRANS_WINDOW <= ATRANS_MAX)
		return sp + mm->context.atrans_kva - ATRANS_WINDOW;
	return sp;
}

/* setup_rt_frame (arch/arm/kernel/signal.c, patched): the frame is at the
 * absolute sp; the siginfo and ucontext pointers the handler gets are
 * offsets, as every pointer it holds */
void rp2350_ofs_sigframe(struct pt_regs *regs)
{
	struct mm_struct *mm = current->mm;

	if (!mm_ofs(mm) || !mm->context.atrans_kva)
		return;
	regs->ARM_r1 -= mm->context.atrans_kva - ATRANS_WINDOW;
	regs->ARM_r2 -= mm->context.atrans_kva - ATRANS_WINDOW;
}

/* restore_sigframe: the registers saved in the frame are relative to the
 * block as it was when the signal came; it may have moved since */
void rp2350_ofs_sigreturn(struct pt_regs *regs)
{
	struct mm_struct *mm = current->mm;

	if (mm_ofs(mm))
		ofs_fix_regs(regs, mm);
}

/*
 * __invalid_entry (entry-v7m.S, patched by apply.sh): a HardFault, or a
 * fault escalated to one because it hit with interrupts off. The fault
 * status, and the windows against what current expects.
 */
void rp2350_atrans_fault_dump(void)
{
	struct mm_struct *mm = current->mm;

	pr_emerg("fault: CFSR %08x HFSR %08x MMFAR %08x BFAR %08x\n",
		 readl_relaxed((void __iomem *)0xe000ed28), readl_relaxed((void __iomem *)0xe000ed2c),
		 readl_relaxed((void __iomem *)0xe000ed34), readl_relaxed((void __iomem *)0xe000ed38));
	pr_emerg("atrans: ATRANS4 %08x ATRANS7 %08x loaded %08lx text %08lx mpu %lu/%lu/%lu KiB\n",
		 readl_relaxed(QMI_ATRANS4), readl_relaxed(QMI_ATRANS7), loaded, loaded_text,
		 mpu_size >> 10, mpu_tsize >> 10, mpu_hsize >> 10);
	if (mm && mm->context.atrans)
		pr_emerg("atrans: %s[%d] block %08lx %lu KiB, text %08lx, swap %s\n",
			 current->comm, task_pid_nr(current), mm->context.atrans_kva,
			 mm->context.atrans_size >> 10,
			 mm->context.atrans->text ? mm->context.atrans->text->kva : 0,
			 mm->context.atrans->swap ? "yes" : "no");
}

/*
 * A swapped-out process comes back when it first needs its memory (see
 * rp2350_atrans_swap_resume): here, for a user access or one of its mmap
 * hooks. 0: resident (or not ATRANS, or the caller can't sleep and gets an
 * error from the access itself).
 */
static inline int atrans_self_in(struct mm_struct *mm, int how)
{
	if (likely(!mm || !mm->context.atrans || mm->context.atrans_kva ||
		   !READ_ONCE(mm->context.atrans->swap)))
		return 0;
	return rp2350_atrans_swap_self(how);
}

/*
 * access_ok() (arch/arm/include/asm/uaccess.h, patched by apply.sh): an
 * ATRANS process's user pointers must lie inside its block (above the
 * thread pointer word). Stock nommu
 * accepts any address, so a syscall could read or write kernel memory.
 */
bool rp2350_atrans_access_ok(unsigned long addr, unsigned long size)
{
	struct mm_struct *mm = current->mm;
	unsigned long win;

	if (!mm || !mm->context.atrans)
		return size <= TASK_SIZE && addr <= TASK_SIZE - size;	/* stock */
	/* zero bytes touch nothing: write(fd, NULL, 0) and musl's {NULL, 0}
	 * second iovec must succeed, as on stock Linux */
	if (!size)
		return true;
	if (addr - ATRANS_WINDOW < ATRANS_MAX || addr - ATRANS_TEXT < ATRANS_TMAX)
		atrans_self_in(mm, ATRANS_SWIN_UACCESS);	/* back from swap */
	/* not the thread pointer word: user mode may not write it, and a
	 * privileged write there faults (MPU region 1 is read-only) */
	win = mm->context.atrans_size;
	if (addr >= ATRANS_WINDOW + ATRANS_TPSIZE && size <= win &&
	    addr - ATRANS_WINDOW <= win - size)
		return true;
	/* an offset process: its block's own addresses too, which the kernel
	 * makes from its sp (the signal frame) */
	if (mm->context.atrans->ofs && mm->context.atrans_kva &&
	    addr >= mm->context.atrans_kva + ATRANS_TPSIZE && size <= win &&
	    addr - mm->context.atrans_kva <= win - size)
		return true;
	/* the shared text and SRAM text, for reading: the write paths (put_user,
	 * copy_to_user, clear_user, futex ops) refuse them, patched in
	 * asm/uaccess.h and asm/futex.h (rp2350_atrans_ro). Only accept the text
	 * window while both the process (ATRANS7 mapped) and its text block are
	 * resident. */
	win = mm_tsize(mm);
	if (mm->context.atrans_kva && win && mm->context.atrans->text &&
	    READ_ONCE(mm->context.atrans->text->kva) &&
	    addr >= ATRANS_TEXT && size <= win && addr - ATRANS_TEXT <= win - size)
		return true;
	win = mm_hsize(mm);
	return win && addr >= RP2350_SRAM_UTEXT && size <= win &&
	       addr - RP2350_SRAM_UTEXT <= win - size;
}
EXPORT_SYMBOL(rp2350_atrans_access_ok);

/*
 * The unchecked user accessors (raw_copy_to/from_user, __put_user,
 * __clear_user; asm/uaccess.h, patched by apply.sh) ask this for a pointer
 * in the data window: true when current has no block under it, so nothing
 * there to touch. A task swapped out while asleep in a syscall and killed
 * because it couldn't come back still returns into that syscall, whose
 * __copy_to_user (select's set_fd_set) trusts the access_ok() it did
 * before sleeping; the empty window would be a BusFault in kernel mode.
 * Not an ATRANS process at all: the window holds someone else's block.
 */
bool rp2350_atrans_gone(unsigned long addr)
{
	struct mm_struct *mm = current->mm;

	atrans_self_in(mm, ATRANS_SWIN_UACCESS);	/* back from swap */
	if (!mm || !mm->context.atrans_kva)
		return true;
	if (addr - ATRANS_TEXT < ATRANS_TMAX) {
		struct rp2350_atrans_mm *a = mm->context.atrans;

		return !a || !a->text || !READ_ONCE(a->text->kva) ||
		       addr - ATRANS_TEXT >= a->text->size;
	}
	return addr - ATRANS_WINDOW >= mm->context.atrans_size;
}
EXPORT_SYMBOL(rp2350_atrans_gone);

/*
 * fault_in_user_writeable() (kernel/futex/core.c, patched by apply.sh):
 * an atomic futex op (pagefault_disable) failed and futex asks to fault
 * the word in, then retries. Stock nommu has nothing to fault in, and
 * fixup_user_fault() is a BUG() there. For an ATRANS process it fails when
 * the process was swapped out while it slept (on a PI futex's rt_mutex,
 * say): bring it back. 0: retry; -EFAULT: the address is bad.
 */
int rp2350_atrans_fault_in(u32 __user *uaddr)
{
	struct mm_struct *mm = current->mm;

	if (atrans_self_in(mm, ATRANS_SWIN_UACCESS) || !mm->context.atrans_kva)
		return -EFAULT;
	return access_ok(uaddr, sizeof(u32)) && !rp2350_atrans_ro(uaddr) ? 0 : -EFAULT;
}

/* TASK_SIZE_MAX: strnlen_user() and strncpy_from_user() check
 * access_ok(str, TASK_SIZE_MAX - str), so it is the block's end. */
unsigned long rp2350_atrans_task_size_max(void)
{
	struct mm_struct *mm = current->mm;

	if (!mm || !mm->context.atrans)
		return TASK_SIZE;
	atrans_self_in(mm, ATRANS_SWIN_UACCESS);	/* back from swap */
	return ATRANS_WINDOW + mm->context.atrans_size;
}
EXPORT_SYMBOL(rp2350_atrans_task_size_max);

/* strnlen_user()/strncpy_from_user() (lib/, patched by apply.sh): the end
 * of the region holding the string, which may be in the text window or SRAM text */
unsigned long rp2350_atrans_str_max(unsigned long addr)
{
	struct mm_struct *mm = current->mm;
	unsigned long tsize, hsize;

	if (mm && mm->context.atrans && addr - ATRANS_TEXT < ATRANS_TMAX)
		atrans_self_in(mm, ATRANS_SWIN_UACCESS);
	tsize = mm_tsize(mm);
	hsize = mm_hsize(mm);
	if (tsize && mm && mm->context.atrans_kva && mm->context.atrans &&
	    mm->context.atrans->text && READ_ONCE(mm->context.atrans->text->kva) &&
	    addr >= ATRANS_TEXT && addr < ATRANS_TEXT + tsize)
		return ATRANS_TEXT + tsize;
	if (hsize && addr >= RP2350_SRAM_UTEXT && addr < RP2350_SRAM_UTEXT + hsize)
		return RP2350_SRAM_UTEXT + hsize;
	return rp2350_atrans_task_size_max();
}
EXPORT_SYMBOL(rp2350_atrans_str_max);

/*
 * A user stack pointer the kernel will write an exception frame below (on
 * every return to user mode, with privileged stores): for an ATRANS process
 * it must leave room for the frame inside the block. Checked on sigreturn
 * (valid_user_regs) and for clone's new stack (copy_thread).
 */
int rp2350_atrans_sp_ok(struct mm_struct *mm, unsigned long sp)
{
	if (!mm || !mm->context.atrans)
		return 1;
	if (mm == current->mm)
		atrans_self_in(mm, ATRANS_SWIN_UACCESS);	/* clone: back from swap */
	if (mm->context.atrans->ofs && mm->context.atrans_kva &&
	    sp >= mm->context.atrans_kva + ATRANS_TPSIZE + 40 &&
	    sp <= mm->context.atrans_kva + mm->context.atrans_size)
		return 1;			/* an offset process's: absolute */
	return sp >= ATRANS_WINDOW + ATRANS_TPSIZE + 40 &&
	       sp <= ATRANS_WINDOW + mm->context.atrans_size;
}

/*
 * Registers from user space (sigreturn, ptrace) also give the xPSR that the
 * exception return loads, and stock valid_user_regs() checks nothing on
 * M-profile. A stacked exception number (IPSR) fails the return's integrity
 * check (INVPC); measured (tests/sigxpsr.c): the fault then repeats some
 * 400,000 times a second, the task never reaches its signal, and with a
 * kernel that isn't preemptible nothing else runs again. Keep the flags,
 * IT/ICI and GE bits; Thumb is the only state M-profile has.
 */
#define V7M_xPSR_USER	0xfe0ffc00UL	/* N Z C V Q, IT/ICI, GE */
#define V7M_xPSR_T	0x01000000UL

int rp2350_atrans_user_regs_ok(struct pt_regs *regs)
{
	regs->ARM_cpsr = (regs->ARM_cpsr & V7M_xPSR_USER) | V7M_xPSR_T;
	if (rp2350_atrans_sp_ok(current->mm, regs->ARM_sp))
		return 1;
	st.badsp++;
	return 0;
}

/* ---- blocks ------------------------------------------------------------------ */

/*
 * Physically contiguous runs of any length. alloc_pages_exact() needs a
 * free buddy block of the next power of two (a 2.1 MiB block needs an
 * aligned, entirely free 4 MiB: with 8 MiB of RAM, at most one such
 * block ever exists). Instead, scan the zone for runs of free buddy
 * blocks, take the smallest run that fits (best fit), pull its blocks off
 * the free lists and give back what lies past the end. The same steps as
 * alloc_contig_range() minus migration, which nommu does not have
 * (CONFIG_CONTIG_ALLOC needs compaction or CMA, both MMU only).
 */
int __isolate_free_page(struct page *page, unsigned int order);
void __putback_isolated_page(struct page *page, unsigned int order, int mt);
void post_alloc_hook(struct page *page, unsigned int order, gfp_t gfp_flags);

#define RUN_MAXBLK	48

static struct zone *run_zone(void)
{
	struct zone *z;

	for_each_populated_zone(z)
		return z;		/* nommu, flat: ZONE_NORMAL only */
	return NULL;
}

/*
 * Take the n free pages at pfn s off the buddy free lists (zone lock held,
 * irqs off; the run must be made of free buddy blocks starting at s) and
 * make them ordinary order-0 pages, as alloc_pages_exact leaves them.
 * Returns false (nothing taken) if the run isn't free or a watermark says
 * no. Called with the lock held, returns with it released.
 *
 * Everything taken here is for processes (blocks, the pool growing, FDPIC
 * copies), so it leaves the kernel the pages up to the high watermark.
 * __isolate_free_page only keeps the min watermark, the same line the
 * kernel's own allocations stop at: the pool growing back for a swap-in
 * would take what the shrinker had just lent the kernel, free memory would
 * sit at min, and a slab page for /proc would run the OOM killer. Processes
 * get the pool, and swap. When swap can't make the room either (the pool
 * full of shared text and of processes that are running), the last try
 * goes down to the low watermark (reserve_low): the kernel keeps min..low,
 * and kswapd wakes. Without that last try, a growth a few KiB short fails
 * even with tens of KiB free above the high watermark.
 */
static struct task_struct *reserve_low;

static bool run_take(struct zone *zone, unsigned long s, unsigned long n, unsigned long flags)
{
	struct { struct page *page; unsigned int order; } blk[RUN_MAXBLK];
	unsigned long pfn, got = 0;
	int nb = 0, i;

	if (zone_page_state(zone, NR_FREE_PAGES) <
	    (reserve_low == current ? low_wmark_pages(zone) : high_wmark_pages(zone)) + n &&
	    system_state == SYSTEM_RUNNING) {
		st.reserve++;
		spin_unlock_irqrestore(&zone->lock, flags);
		return false;
	}
	for (pfn = s; got < n; ) {
		struct page *pg = pfn_to_page(pfn);
		unsigned int order;

		if (pfn >= zone_end_pfn(zone) || !PageBuddy(pg))
			goto undo;
		order = page_private(pg);	/* buddy_order() */
		if (nb == RUN_MAXBLK || !__isolate_free_page(pg, order))
			goto undo;		/* watermark */
		blk[nb].page = pg;
		blk[nb].order = order;
		nb++;
		pfn += 1UL << order;
		got += 1UL << order;
	}
	spin_unlock_irqrestore(&zone->lock, flags);
	for (i = 0; i < nb; i++) {
		post_alloc_hook(blk[i].page, blk[i].order, GFP_KERNEL);
		set_page_count(blk[i].page, 1);
		if (blk[i].order)
			split_page(blk[i].page, blk[i].order);
	}
	for (pfn = s + n; pfn < s + got; pfn++)	/* the last block's overhang */
		__free_page(pfn_to_page(pfn));
	return true;
undo:
	while (nb--)
		__putback_isolated_page(blk[nb].page, blk[nb].order,
					get_pageblock_migratetype(blk[nb].page));
	spin_unlock_irqrestore(&zone->lock, flags);
	return false;
}

/* best fit: the smallest run of free buddy blocks that holds n pages */
static unsigned long run_alloc(unsigned long n)
{
	unsigned long flags, pfn, end, s, best = 0, bestlen = ULONG_MAX;
	struct zone *zone = run_zone();

	if (!zone)
		return 0;
	drain_local_pages(zone);	/* free pages parked on the per-cpu lists */
	spin_lock_irqsave(&zone->lock, flags);
	pfn = zone->zone_start_pfn;
	end = zone_end_pfn(zone);
	while (pfn < end) {
		if (!PageBuddy(pfn_to_page(pfn))) {
			pfn++;
			continue;
		}
		for (s = pfn; pfn < end && PageBuddy(pfn_to_page(pfn)); )
			pfn += 1UL << page_private(pfn_to_page(pfn));
		if (pfn - s >= n && pfn - s < bestlen) {
			best = s;
			bestlen = pfn - s;
		}
	}
	if (bestlen == ULONG_MAX) {
		spin_unlock_irqrestore(&zone->lock, flags);
		return 0;
	}
	if (!run_take(zone, best, n, flags))
		return 0;
	return (unsigned long)page_address(pfn_to_page(best));
}

/* Extend the block at kva from size to nsize bytes in place, if the pages
 * just past it are free. (A free buddy block holding the first page past
 * the block starts there: the page before it is ours.) */
static bool run_extend(unsigned long kva, unsigned long size, unsigned long nsize)
{
	struct zone *zone = run_zone();
	unsigned long flags;

	if (atrans_pool_has(kva))
		return atrans_pool_extend(kva, nsize);
	if (!zone)
		return false;
	drain_local_pages(zone);
	spin_lock_irqsave(&zone->lock, flags);
	return run_take(zone, virt_to_pfn((void *)(kva + size)), (nsize - size) >> PAGE_SHIFT, flags);
}

/*
 * Take the free pages at kva, up to max bytes, as far as they are free
 * (the pool growing into the page allocator's memory just past its end:
 * the page before kva is the pool's, so a free buddy block holding kva
 * starts at kva). Returns the bytes taken.
 */
unsigned long atrans_run_take_at(unsigned long kva, unsigned long max)
{
	struct zone *zone = run_zone();
	unsigned long flags, pfn = virt_to_pfn((void *)kva), p, got = 0, n = max >> PAGE_SHIFT;
	int nb = 0;

	if (!zone || !n)
		return 0;
	drain_local_pages(zone);
	spin_lock_irqsave(&zone->lock, flags);
	for (p = pfn; got < n && nb < RUN_MAXBLK && p < zone_end_pfn(zone) &&
	     PageBuddy(pfn_to_page(p)); nb++) {
		got += 1UL << page_private(pfn_to_page(p));
		p = pfn + got;
	}
	n = min(n, got);
	if (!n) {
		spin_unlock_irqrestore(&zone->lock, flags);
		return 0;
	}
	if (!run_take(zone, pfn, n, flags))
		return 0;
	return n << PAGE_SHIFT;
}

static void drop_caches(void);

/*
 * For mm/nommu.c's do_mmap_private (FDPIC programs' copies and anonymous
 * memory): alloc_pages_exact wants a free power-of-two block, and without
 * compaction a few scattered pages can deny one while MemFree is high; then
 * the OOM killer runs. Try harder first: an exact run anywhere, then the
 * page cache dropped, then the ATRANS pool's free space lent, swapping
 * ATRANS processes out (the longest asleep first) to make some. Then
 * reclaim, but no OOM killer: the mmap (or the exec it is part of) fails
 * with ENOMEM, and the programs already running keep going.
 */
void *rp2350_alloc_exact(size_t size)
{
	unsigned long n = PAGE_ALIGN(size) >> PAGE_SHIFT;
	void *p = alloc_pages_exact(size, GFP_KERNEL | __GFP_NORETRY | __GFP_NOWARN);
	int i;

	if (!p)
		p = (void *)run_alloc(n);
	if (!p) {
		drop_caches();
		p = (void *)run_alloc(n);
	}
	if (!p && atrans_pool_lend(n))
		p = (void *)run_alloc(n);
	/* a block in the pool comes back as pool space to lend, one outside
	 * it as free pages */
	for (i = 0; !p && i < 8 && rp2350_atrans_swap_out_idle(); i++) {
		p = (void *)run_alloc(n);
		if (!p && atrans_pool_lend(n))
			p = (void *)run_alloc(n);
	}
	if (!p)
		p = alloc_pages_exact(size, GFP_KERNEL | __GFP_RETRY_MAYFAIL | __GFP_NOWARN);
	return p;
}

/* weak defaults, overridden by rp2350-atrans-swap.c */
bool __weak rp2350_atrans_swap_reclaim(unsigned long size)
{
	return false;
}

void __weak rp2350_atrans_swap_exit(struct mm_struct *mm)
{
}

bool __weak rp2350_atrans_swap_out_idle(void)
{
	return false;
}

bool __weak rp2350_atrans_swap_zmove(struct mm_struct *mm, unsigned long src, unsigned long dst,
				     unsigned long size)
{
	return false;
}

int __weak rp2350_atrans_swap_self(int how)
{
	return 0;
}

int __weak rp2350_atrans_swap_diag(char *buf, int len)
{
	return scnprintf(buf, len, "no swap");
}

int __weak rp2350_atrans_swap_access(struct mm_struct *mm, unsigned long addr, void *buf,
				     int len, int write)
{
	return 0;
}

/*
 * Clean page cache sits in free memory as scattered pages, so the runs
 * a block needs are not there even with MemAvailable high (a compiler that
 * read libc.a and headers once). Drop it, as drop_caches=1 does, before
 * failing or swapping: fs/drop_caches.c's drop_pagecache_sb, which is static.
 */
static void drop_pagecache_sb(struct super_block *sb, void *unused)
{
	struct inode *inode, *toput = NULL;

	spin_lock(&sb->s_inode_list_lock);
	list_for_each_entry(inode, &sb->s_inodes, i_sb_list) {
		spin_lock(&inode->i_lock);
		if ((inode->i_state & (I_FREEING | I_WILL_FREE | I_NEW)) ||
		    (mapping_empty(inode->i_mapping) && !need_resched())) {
			spin_unlock(&inode->i_lock);
			continue;
		}
		__iget(inode);
		spin_unlock(&inode->i_lock);
		spin_unlock(&sb->s_inode_list_lock);
		invalidate_mapping_pages(inode->i_mapping, 0, -1);
		iput(toput);
		toput = inode;
		cond_resched();
		spin_lock(&sb->s_inode_list_lock);
	}
	spin_unlock(&sb->s_inode_list_lock);
	iput(toput);
}

static void drop_caches(void)
{
	lru_add_drain_all();
	iterate_supers(drop_pagecache_sb, NULL);
	drop_slab();
	st.drops++;
}

static void drop_caches_fn(struct work_struct *w)
{
	drop_caches();
}

static DECLARE_WORK(drop_work, drop_caches_fn);

/*
 * drop_caches() for a block wanted inside swap code: a swap-in may run
 * inside a syscall (a user access), with whatever locks the task holds. A
 * task swapped out in umount, remount or sync holds its filesystem's
 * s_umount, which iterate_supers() would wait for, for ever, with swap_lock
 * held. So only the slab caches here (their shrinkers only trylock
 * s_umount), and the page cache from a worker, for the swap-in's retries.
 */
static void drop_caches_swapping(void)
{
	lru_add_drain_all();
	drop_slab();
	queue_work(system_long_wq, &drop_work);
}

/*
 * A new block with no dirty cache lines under its kernel address (callers
 * fill it next, through the uncached alias, the window or, for swap I/O,
 * the kva): physically contiguous, exactly `size`. No OOM killer: the
 * caller gets ENOMEM. alloc_pages_exact is the fallback, as it may reclaim
 * a little.
 *
 * Only memory from the page allocator needs the cache flushed: the kernel
 * may have left dirty lines under its kva, which written back later would
 * land on the block's contents. A pool block has none (the pool flushes
 * when pages join it, rp2350-atrans-pool.c, and whoever writes a block
 * through its kva flushes before letting go of it: swap I/O), nor any
 * window lines (only the loaded block has them), so it skips the flush,
 * and the 16 KiB cache keeps the kernel's and the current process's
 * working sets.
 */
#define BLOCK_WAIT	(3 * HZ)

/* the pool first (rp2350-atrans-pool.c), then a run of the page allocator */
static void *block_try(unsigned long size, bool *pooled)
{
	void *p = (void *)atrans_pool_alloc(size);

	*pooled = p;
	return p ?: (void *)run_alloc(size >> PAGE_SHIFT);
}

unsigned long block_alloc(unsigned long size)
{
	unsigned long r0 = st.reserve, tries = 0;
	unsigned long flags, until;
	bool pooled;
	void *p = block_try(size, &pooled);

	if (!p)
		p = alloc_pages_exact(size, GFP_KERNEL | __GFP_NORETRY | __GFP_NOWARN);
	if (!p)
		p = (void *)run_alloc(size >> PAGE_SHIFT);
	if (!p) {
		/* the pool may grow into what this frees */
		if (test_thread_flag(TIF_ATRANS_SWAP))
			drop_caches_swapping();
		else
			drop_caches();
		p = block_try(size, &pooled);
	}
	/* swap other processes out (may sleep; callers re-check that their
	 * block is loaded after block_alloc). For BLOCK_WAIT at most: each
	 * swap-out can succeed and the room still go elsewhere (to the
	 * process just swapped out, waking), and then the exec, fork or
	 * growth fails with ENOMEM instead of waiting for ever. */
	until = jiffies + BLOCK_WAIT;
	while (!p && (++tries, rp2350_atrans_swap_reclaim(size))) {
		p = block_try(size, &pooled);	/* swap-out may have freed pool space */
		if (!p && (time_after(jiffies, until) || fatal_signal_pending(current))) {
			st.gaveup++;
			break;
		}
	}
	if (!p) {
		/* swap can't make the room: down to the low watermark */
		struct task_struct *prev = reserve_low;

		reserve_low = current;
		p = block_try(size, &pooled);
		reserve_low = prev;
		if (p)
			st.lowres++;
	}
	if (!p) {
		struct zone *z = run_zone();
		unsigned long ps, pf, pl;
		char d[200];

		st.nomem++;
		atrans_pool_diag(&ps, &pf, &pl);
		rp2350_atrans_swap_diag(d, sizeof(d));
		pr_info_ratelimited("rp2350-atrans: %s[%d]: no %lu KiB block: pool %lu KiB, free %lu, largest %lu; free pages %lu KiB (min %lu low %lu high %lu); %lu runs refused for the kernel's reserve; %lu swap rounds: %s\n",
				    current->comm, task_pid_nr(current), size >> 10, ps >> 10, pf >> 10,
				    pl >> 10, z ? zone_page_state(z, NR_FREE_PAGES) << 2 : 0,
				    z ? min_wmark_pages(z) << 2 : 0, z ? low_wmark_pages(z) << 2 : 0,
				    z ? high_wmark_pages(z) << 2 : 0, st.reserve - r0, tries, d);
		return 0;
	}
	if (!pooled) {
		local_irq_save(flags);
		xip_flush_all();
		local_irq_restore(flags);
	}
	st.live++;
	st.live_bytes += size;
	return (unsigned long)p;
}

/* the page allocator's run allocator, for the pool (taken at boot) */
unsigned long __init block_alloc_run(unsigned long size)
{
	return run_alloc(size >> PAGE_SHIFT);
}

void block_free(unsigned long kva, unsigned long size)
{
	if (atrans_pool_has(kva))
		atrans_pool_free(kva);
	else
		free_pages_exact((void *)kva, size);
	st.live--;
	st.live_bytes -= size;
}

/* keep the first nsize bytes (pages, at least one) of a block, free the rest */
void block_trim(unsigned long kva, unsigned long size, unsigned long nsize)
{
	if (nsize >= size)
		return;
	if (atrans_pool_has(kva))
		atrans_pool_trim(kva, nsize);
	else
		free_pages_exact((void *)(kva + nsize), size - nsize);	/* (runs are split pages) */
	st.live_bytes -= size - nsize;
}

/*
 * The mm's RSS counters, which /proc/<pid>/stat, statm and status,
 * getrusage() and the OOM killer read: the block is anonymous memory
 * (MM_ANONPAGES), the shared text file memory (MM_FILEPAGES, counted in
 * every process sharing it, as file pages are with an MMU), and what swap
 * holds of the process MM_SWAPENTS (rp2350-atrans-swap.c). The high-water
 * mark is kept before any of them drops, as the MMU code does.
 */
void atrans_rss_set(struct mm_struct *mm, int member, unsigned long pages)
{
	long d = (long)pages - (long)get_mm_counter(mm, member);

	if (!d)
		return;
	if (d < 0 && member != MM_SWAPENTS)
		update_hiwater_rss(mm);
	percpu_counter_add(&mm->rss_stat[member], d);	/* (add_mm_counter traces: MMU only) */
}

void set_block(struct mm_struct *mm, unsigned long kva, unsigned long size)
{
	mm->context.atrans_kva = kva;
	mm->context.atrans_size = size;
	mm->total_vm = size >> PAGE_SHIFT;	/* swap-out sets the size it had */
	atrans_rss_set(mm, MM_ANONPAGES, size >> PAGE_SHIFT);
	atrans_rss_set(mm, MM_FILEPAGES, mm_tsize(mm) >> PAGE_SHIFT);
}

/* May the pool move this block now? (rp2350-atrans-pool.c) */
bool atrans_may_move(struct mm_struct *mm, struct atrans_text *t)
{
	struct mm_struct *cur = current->mm;

	if (mm)
		return mm != cur || test_thread_flag(TIF_ATRANS_ALLOC);
	if (t)
		return t->users && !t->ofs && !READ_ONCE(t->evicting) &&
		       (!cur || !cur->context.atrans || cur->context.atrans->text != t ||
			test_thread_flag(TIF_ATRANS_ALLOC));
	return false;			/* being filled */
}

/*
 * PSRAM to PSRAM through the uncached alias, in chunks through a bounce
 * buffer. Uncached loads and stores alternating word by word cost the QMI
 * a new command each (9.5 MB/s, docs/qmi-atrans.md); a chunk read in one
 * sequential run and written out in another lets COOLDOWN keep each run in
 * one burst (up to PAGEBREAK, 1 KiB: bigger chunks gain nothing). With
 * CONFIG_RP2350_HOT_TEXT, the bounce buffer lives in .sram.bss (zero XIP
 * cache fills, zero cache pollution, and zero dirty writebacks on the next
 * switch) and the copy loop itself runs from .sram.text using 32-byte
 * ldmia/stmia bursts to eliminate per-chunk memcpy call overhead.
 * One buffer: the callers don't sleep (UP, not preemptible) and no
 * interrupt handler copies blocks.
 */
#define BOUNCE		1024
#ifdef CONFIG_RP2350_HOT_TEXT
#define ATRANS_SRAM_TEXT	__section(".sram.text") noinline
static u8 bounce[BOUNCE] __section(".sram.bss") __aligned(32);
#else
#define ATRANS_SRAM_TEXT
static u8 bounce[BOUNCE] __aligned(32);
#endif

static __always_inline void psram_chunk_copy(void *dst, const void *src, unsigned long c)
{
#ifdef CONFIG_CPU_V7M
	if (likely(c >= 32 && (((unsigned long)dst | (unsigned long)src) & 3) == 0)) {
		void *d = dst;
		const void *s = src;
		unsigned long rem = c & ~31UL;

		asm volatile (
			"1:\n\t"
			"ldmia %0!, {r3, r4, r5, r6, r8, r9, r10, ip}\n\t"
			"stmia %1!, {r3, r4, r5, r6, r8, r9, r10, ip}\n\t"
			"subs  %2, %2, #32\n\t"
			"bne   1b\n\t"
			: "+r" (s), "+r" (d), "+r" (rem)
			:
			: "r3", "r4", "r5", "r6", "r8", "r9", "r10", "ip", "cc", "memory"
		);
		c &= 31UL;
		if (likely(!c))
			return;
		memcpy(d, s, c);
		return;
	}
#endif
	memcpy(dst, src, c);
}

/* forward: dst below src, or apart */
static void ATRANS_SRAM_TEXT psram_copy(void *dst, const void *src, unsigned long n)
{
	unsigned long c;

	for (; n; n -= c, dst += c, src += c) {
		c = min(n, BOUNCE);
		psram_chunk_copy(bounce, src, c);
		psram_chunk_copy(dst, bounce, c);
	}
}

/* any overlap: a chunk is all read before any of it is written, so a move
 * up goes from the end */
static void ATRANS_SRAM_TEXT psram_move(void *dst, const void *src, unsigned long n)
{
	unsigned long c;

	if (dst <= src || dst >= src + n) {
		psram_copy(dst, src, n);
		return;
	}
	while (n) {
		c = min(n, BOUNCE);
		n -= c;
		psram_chunk_copy(bounce, src + n, c);
		psram_chunk_copy(dst + n, bounce, c);
	}
}

/*
 * Move a block that isn't in use from src to dst (the pool's compaction,
 * rp2350-atrans-pool.c): mm's data block, or the shared text t. Another
 * process's block only if its mmap lock is free (not growing, forking,
 * being swapped out or read through /proc); the current process's only
 * when it allows it (TIF_ATRANS_ALLOC), and then the windows are repointed at
 * once. Otherwise at the next switch to the process. Copied through the
 * uncached alias. Nothing here sleeps, so no task runs meanwhile (UP, not
 * preemptible).
 *
 * The cache is flushed first only when a window shows the block, or the
 * windows are repointed: a block no window shows has no lines (window
 * lines belong to the loaded blocks, text lines are never dirty), and pool
 * memory has no dirty lines under its kva (block_alloc), dst included.
 */
bool atrans_block_move(struct mm_struct *mm, struct atrans_text *t, unsigned long src,
		       unsigned long dst, unsigned long size)
{
	struct mm_struct *cur = current->mm;
	bool locked = false, self;
	unsigned long flags;

	if (!atrans_may_move(mm, t))
		return false;
	if (mm) {
		self = mm == cur;
		/*
		 * atrans_grow and fork already hold cur->mmap_lock (TIF_ATRANS_LOCKED).
		 * Self swap-in (atrans_kva == 0) moves its own compressed image under
		 * swap_lock, even when entered with cur->mmap_lock held (SWIN_LOCKED).
		 */
		if (!self || (!test_thread_flag(TIF_ATRANS_LOCKED) && mm->context.atrans_kva)) {
			if (!down_write_trylock(&mm->mmap_lock))
				return false;
			locked = true;
		}
		/* swapped out: its compressed image, if it is one */
		if (!mm->context.atrans_kva && mm->context.atrans && mm->context.atrans->swap) {
			bool ok = rp2350_atrans_swap_zmove(mm, src, dst, size);

			if (locked)
				up_write(&mm->mmap_lock);
			return ok;
		}
		if (mm->context.atrans_kva != src || mm->context.atrans_size != size ||
		    (mm->context.atrans && mm->context.atrans->swap))
			goto no;
	} else {
		if (t->kva != src || t->size != size)
			return false;
		self = cur && cur->context.atrans && cur->context.atrans->text == t;
	}
	local_irq_save(flags);
	/* an offset process's lines are under the kva, dirty or not, and
	 * stay there across switches */
	if (self || (mm && loaded == src) || (t && loaded_text == src) || mm_ofs(mm))
		xip_flush_all();	/* its window lines to PSRAM */
	if (mm && loaded == src)
		atrans_map(0, 0);
	if (t && loaded_text == src) {
		/* ATRANS7 is rewritten only along with ATRANS4: unload both */
		atrans_map(0, 0);
		writel_relaxed(0, QMI_ATRANS7);
		readl_relaxed(QMI_ATRANS7);
		loaded_text = 0;
	}
	local_irq_restore(flags);
	psram_move(notrans(dst), notrans(src), size);
	dsb(sy);
	local_irq_save(flags);
	if (mm_ofs(mm)) {
		/* it runs at dst's kva: no stale line may hit there */
		xip_flush_all();
		st.ofs_moves++;
	}
	if (mm)
		mm->context.atrans_kva = dst;
	else
		t->kva = dst;
	/*
	 * current goes on running: its windows, now. Unless its data block
	 * isn't there (being swapped in: this move is the room being made
	 * for it): then nothing is mapped at ATRANS_TP, both windows stay
	 * unloaded, and the swap-in loads them once the block is back
	 * (ensure_loaded).
	 */
	if (self && mm_ofs(cur)) {
		local_irq_restore(flags);
		ofs_load(cur);		/* its registers, MPU, base */
		local_irq_save(flags);
	} else if (self && cur->context.atrans_kva) {
		atrans_map(cur->context.atrans_kva, cur->context.atrans_size);
		text_map(cur);
		mpu_confine(cur);
		tp_store(current_thread_info()->tp_value[0]);
	}
	local_irq_restore(flags);
	if (locked)
		up_write(&mm->mmap_lock);
	return true;
no:
	if (locked)
		up_write(&mm->mmap_lock);
	return false;
}

/* end of what is in use: brk or the highest mapped page */
unsigned long used_top(struct mm_struct *mm)
{
	struct rp2350_atrans_mm *a = mm->context.atrans;
	unsigned long top = PAGE_ALIGN(mm->brk), last;

	last = find_last_bit(a->map, ATRANS_PAGES);
	if (last < ATRANS_PAGES)
		top = max(top, ATRANS_WINDOW + ((last + 1) << PAGE_SHIFT));
	return top;
}

static void set_end_brk(struct mm_struct *mm)
{
	struct rp2350_atrans_mm *a = mm->context.atrans;
	unsigned long first = find_first_bit(a->map, ATRANS_PAGES);

	mm->context.end_brk = ATRANS_WINDOW + (first << PAGE_SHIFT);
}

/*
 * Copy what mm uses from the window (mm is current and loaded) to the block
 * at dst, through its uncached alias: the stack from sp up (all of it if sp
 * is elsewhere or other tasks share mm), image and heap to brk, and the
 * mapped pages. Returns the number of bytes copied.
 */
/*
 * The parts of mm's data block in use, as window offsets: the stack from sp
 * up (all of it if sp is elsewhere or other tasks share mm), image and heap
 * to brk, and the mapped runs. Shared text is not part of it. Used by fork,
 * growth and swap-out.
 */
void atrans_for_each_used(struct mm_struct *mm, unsigned long sp,
			  void (*fn)(unsigned long off, unsigned long len, void *arg), void *arg)
{
	struct rp2350_atrans_mm *a = mm->context.atrans;
	unsigned long lo = ATRANS_WINDOW, hi = ALIGN(mm->brk, 4);
	unsigned int rs, re;

	if (atomic_read(&mm->mm_users) == 1 && sp >= ATRANS_WINDOW && sp < a->stack_top)
		lo = sp & ~7UL;
	fn(lo - ATRANS_WINDOW, hi - lo, arg);
	for_each_set_bitrange(rs, re, a->map, ATRANS_PAGES)
		fn((unsigned long)rs << PAGE_SHIFT, (unsigned long)(re - rs) << PAGE_SHIFT, arg);
}

struct copy_arg {
	unsigned long dst, src, n;
};

/* uncached to uncached, through the bounce buffer */
static void copy_range(unsigned long off, unsigned long len, void *v)
{
	struct copy_arg *c = v;

	psram_copy(notrans(c->dst) + off, notrans(c->src) + off, len);
	c->n += len;
}

/*
 * The window's dirty lines are cleaned first, and the block read through
 * its uncached alias: reading the window through the cache fills 8-byte
 * lines (23 MB/s), and those fills evict the bounce buffer (16 MB/s for
 * the copy, against 24 MB/s uncached; measured on the board, 256 KiB).
 * mm is current and loaded; nothing here sleeps.
 */
static unsigned long copy_used(struct mm_struct *mm, unsigned long dst, unsigned long sp)
{
	struct copy_arg c = { dst, mm->context.atrans_kva, 0 };
	unsigned long flags;

	local_irq_save(flags);
	xip_flush_all();
	local_irq_restore(flags);
	atrans_for_each_used(mm, sp, copy_range, &c);
	dsb(sy);
	if (mm_ofs(mm)) {
		/* the copy is run at its kva: no stale line may hit there */
		local_irq_save(flags);
		xip_flush_all();
		local_irq_restore(flags);
		st.ofs_flushes++;
	}
	return c.n;
}

/* Make sure current's block is loaded (it is, unless something is badly
 * off), before reading it through the window. */
void ensure_loaded(struct mm_struct *mm)
{
	unsigned long flags;

	if (mm_ofs(mm)) {
		ofs_load(mm);		/* no window: the kernel uses its kva */
		return;
	}
	local_irq_save(flags);
	if (loaded != mm->context.atrans_kva) {
		xip_flush_all();
		atrans_map(mm->context.atrans_kva, mm->context.atrans_size);
		text_map(mm);
		mpu_confine(mm);
		tp_store(current_thread_info()->tp_value[0]);
	}
	local_irq_restore(flags);
}

/* Size to grow to when `need` bytes of window are needed: what is needed
 * plus slack (an eighth of the old size, at least ATRANS_SLACK), but never
 * a bigger power-of-two run than `need` itself needs (that is what
 * alloc_pages_exact has to find free). Growing by half again kept up to a
 * third of the block unused at a process's peak (rsc's compiles: ~480 KiB
 * of 2 MiB), and ru_maxrss counts it. */
static unsigned long grow_target(unsigned long old, unsigned long need)
{
	unsigned long want = need + max(ATRANS_SLACK, old / 8);

	want = PAGE_ALIGN(min(want, ATRANS_MAX));
	if (get_order(want) > get_order(need))
		want = min(PAGE_SIZE << get_order(need), ATRANS_MAX);
	return max(want, need);
}

/*
 * Grow current's block to cover at least `need` bytes of window: allocate,
 * copy what is in use, repoint ATRANS4 and the MPU, free the old block.
 * mm == current->mm, mmap lock held for writing.
 *
 * *clean: the window address from which up the cache holds no line of the
 * block now (ATRANS_WEND: unknown), for the caller zeroing or filling the
 * new room through the uncached alias right away (win_zero), before
 * anything else can touch the window. Growth in place leaves no line past
 * the old size (nothing reaches past SIZE, and every earlier shrink or move
 * flushed); a flush leaves none at all.
 */
static int atrans_grow(struct mm_struct *mm, unsigned long need, unsigned long *clean)
{
	unsigned long old = mm->context.atrans_size, okva = mm->context.atrans_kva;
	unsigned long size, kva, flags, n;
	unsigned int prev;
	u32 c0, c;
	int i;

	*clean = ATRANS_WEND;
	need = PAGE_ALIGN(need);
	if (need <= old)
		return 0;
	if (need > ATRANS_MAX || mm != current->mm)
		return -ENOMEM;
	size = grow_target(old, need);
	/* in place, when the pages after the block are free (in the pool: can
	 * be made free, moving this block too): no copy, and no second block
	 * while the first is still held */
	prev = atrans_alloc_begin(true);
	n = run_extend(okva, old, size);
	if (!n && size > need) {
		okva = mm->context.atrans_kva;
		n = run_extend(okva, old, size = need);
	}
	/*
	 * Still in place, after swapping others out to make room for just the
	 * growth: a second block means old and new at once (a 640 KiB block
	 * growing by 16 KiB would ask swap for 656 KiB, which a full pool may
	 * have no way to give).
	 */
	for (i = 0; !n && i < 3 && rp2350_atrans_swap_reclaim(need - old); i++)
		n = run_extend(mm->context.atrans_kva, old, size = need);
	atrans_alloc_end(prev);
	okva = mm->context.atrans_kva;		/* the pool may have moved it */
	if (n) {
in_place:
		if (mm_ofs(mm)) {
			/* no window: the new pages are zeroed through the kva
			 * (win_zero), coherent with whatever lines are there */
			set_block(mm, okva, size);
			ofs_load(mm);
			if (atrans_pool_has(okva)) {
				/* the pool's new pages have no kva lines */
				*clean = ATRANS_WINDOW + old;
				atrans_pool_own(okva, mm, NULL);
			}
			st.live_bytes += size - old;
			st.grows_inplace++;
			return 0;
		}
		local_irq_save(flags);
		/*
		 * Pages from the page allocator may have stale lines under
		 * their kva, and a different BASE needs a flush; a pool
		 * block that stays where the window shows it only gets a
		 * bigger SIZE: its lines stay valid, and the pool's new pages
		 * have no kva lines (block_alloc).
		 */
		if (!atrans_pool_has(okva) || loaded != okva) {
			bool reload = loaded != okva;

			xip_flush_all();
			*clean = reload ? ATRANS_WINDOW + ATRANS_TPSIZE : ATRANS_WINDOW;
			atrans_map(okva, size);
			set_block(mm, okva, size);
			if (reload)
				text_map(mm);
			mpu_confine(mm);
			if (reload)
				tp_store(current_thread_info()->tp_value[0]);
		} else {
			*clean = ATRANS_WINDOW + old;
			atrans_map(okva, size);
			set_block(mm, okva, size);
			mpu_confine(mm);
		}
		local_irq_restore(flags);
		if (atrans_pool_has(okva))
			atrans_pool_own(okva, mm, NULL);
		st.live_bytes += size - old;
		st.grows_inplace++;
		return 0;
	}
	size = grow_target(old, need);
	prev = atrans_alloc_begin(true);		/* the pool may move this block meanwhile */
	kva = block_alloc(size);
	if (!kva && size > need)
		kva = block_alloc(size = need);
	atrans_alloc_end(prev);
	if (!kva) {
		/* no second block: in place, at the low watermark */
		struct task_struct *rprev = reserve_low;

		prev = atrans_alloc_begin(true);
		reserve_low = current;
		n = run_extend(mm->context.atrans_kva, old, size = need);
		reserve_low = rprev;
		atrans_alloc_end(prev);
		okva = mm->context.atrans_kva;
		if (n) {
			st.lowres++;
			goto in_place;
		}
		pr_info_ratelimited("rp2350-atrans: %s[%d] can't grow from %lu to %lu KiB\n",
				    current->comm, task_pid_nr(current), old >> 10, need >> 10);
		return -ENOMEM;
	}
	okva = mm->context.atrans_kva;
	ensure_loaded(mm);
	c0 = cycles();
	/* nothing below sleeps: no other task can touch the window meanwhile;
	 * copy_used() already flushed the window lines of the old block */
	n = copy_used(mm, kva, user_wsp(mm, current_pt_regs()));
	if (mm_ofs(mm)) {
		set_block(mm, kva, size);
		ofs_load(mm);		/* registers onto the new block */
	} else {
		local_irq_save(flags);
		atrans_map(kva, size);
		set_block(mm, kva, size);
		mpu_confine(mm);
		tp_store(current_thread_info()->tp_value[0]);	/* not copied */
		local_irq_restore(flags);
	}
	if (atrans_pool_has(kva))
		atrans_pool_own(kva, mm, NULL);
	*clean = ATRANS_WINDOW + ATRANS_TPSIZE;		/* (tp_store's line) */
	block_free(okva, old);
	c = cycles() - c0;
	st.grows++;
	st.grow_bytes += n;
	st.grow_cycles += c;
	if (c > st.grow_max)
		st.grow_max = c;
	return 0;
}

/*
 * Highest user stack pointer of any task sharing mm that lies inside its
 * current block (0 if none). On ARMv7-M every return to user mode writes an
 * exception frame below ARM_sp with privileged stores, so shrinking a block
 * must never cut off a live SP — for example when musl's __unmapself() calls
 * munmap() on its own thread stack just before exit().
 */
static unsigned long sp_top(struct mm_struct *mm)
{
	unsigned long lim = ATRANS_WINDOW + mm->context.atrans_size;
	unsigned long hi = 0;
	struct task_struct *g, *t;

	if (mm == current->mm && atomic_read(&mm->mm_users) == 1) {
		unsigned long sp = user_wsp(mm, current_pt_regs());

		return sp > ATRANS_WINDOW && sp <= lim ? sp : 0;
	}
	rcu_read_lock();
	for_each_process_thread(g, t) {
		unsigned long sp;

		if (READ_ONCE(t->mm) != mm || !try_get_task_stack(t))
			continue;
		sp = user_wsp(mm, task_pt_regs(t));
		put_task_stack(t);
		if (sp > ATRANS_WINDOW && sp <= lim && sp > hi)
			hi = sp;
	}
	rcu_read_unlock();
	return hi;
}

/* Give back the top of current's block in place when much of it is unused
 * (after munmap or a brk shrink). mmap lock held for writing. */
static void atrans_maybe_shrink(struct mm_struct *mm)
{
	unsigned long size = mm->context.atrans_size, kva = mm->context.atrans_kva;
	unsigned long used, nsize, flags;

	if (mm != current->mm)
		return;
	used = max(used_top(mm), PAGE_ALIGN(sp_top(mm))) - ATRANS_WINDOW;
	if (size - used < max(ATRANS_SHRINK, size / 4))
		return;
	nsize = PAGE_ALIGN(used + ATRANS_SLACK);
	if (nsize >= size)
		return;
	ensure_loaded(mm);
	local_irq_save(flags);
	xip_flush_all();		/* no dirty lines may land in the freed tail */
	if (!mm_ofs(mm))
		atrans_map(kva, nsize);
	set_block(mm, kva, nsize);
	mpu_confine(mm);
	local_irq_restore(flags);
	if (atrans_pool_has(kva))
		atrans_pool_trim(kva, nsize);
	else
		free_pages_exact((void *)(kva + nsize), size - nsize);
	st.live_bytes -= size - nsize;
	st.shrinks++;
}

/* ---- shared text ------------------------------------------------------------- */

/*
 * Read len bytes of file at *pos into the text block at kva, at offset off,
 * through the bounce page b and the uncached alias (any block: one in the
 * high pool has no kernel address, and through the cached kva every line
 * would be read from PSRAM first and written back later). Returns the
 * bytes read or an error.
 */
static ssize_t text_read(struct file *file, void *b, unsigned long kva, unsigned long off,
			 size_t len, loff_t *pos)
{
	ssize_t r = 0, done = 0;

	while ((size_t)done < len) {
		r = kernel_read(file, b, min_t(size_t, len - done, PAGE_SIZE), pos);
		if (r <= 0)
			break;
		memcpy(notrans(kva) + off + done, b, r);
		done += r;
	}
	return done ?: r;
}

/* a text block already loaded for this file, with one more user; NULL if
 * none. text_lock held. */
static struct atrans_text *text_find(struct inode *inode, struct timespec64 *mtime,
				     unsigned long size, unsigned long hot_end, bool ofs)
{
	struct atrans_text *t;

	list_for_each_entry(t, &texts, list) {
		if (t->inode == inode && t->isize == i_size_read(inode) &&
		    timespec64_equal(&t->mtime, mtime) && t->size == size &&
		    t->hot_end == hot_end && t->ofs == ofs) {
			t->users++;
			st.text_hits++;
			return t;
		}
	}
	return NULL;
}

static int text_load(struct atrans_text *t);
static void text_put(struct atrans_text *t, bool out);
static void text_maybe_evict(struct atrans_text *t);

/*
 * The text of the program being exec'd (its PT_LOADs in the text window,
 * all read-only, ending at thi): an existing block for the same file, or a
 * new one filled from it, through the uncached alias: no window maps the
 * new block yet, and block_alloc left no dirty line under its kva, so the
 * filled block needs no flush. Only what no segment covers is zeroed (the
 * segments have no bss): the gaps between them and the end of the last
 * page. A program with SRAM text (hhi, up to RP2350_SRAM_UTEXT_END) gets
 * those segments read straight into SRAM, which no cache stands in front
 * of, under utext_mutex.
 *
 * text_lock is not held across block_alloc() and the reads: block_alloc may
 * swap others out, and dropping the last reference to a victim's mm there
 * runs its exit, whose text_put() takes text_lock. So the block is
 * allocated and filled unlocked, and the list is searched again before the
 * new text goes in: an exec of the same file that finished meanwhile wins,
 * and this copy is freed.
 */
static struct atrans_text *text_get(struct linux_binprm *bprm, struct elf32_phdr *ph, int n,
				    unsigned long tlo, unsigned long thi, unsigned long hhi,
				    u32 **ofs_tab, unsigned int nsites, unsigned int nwins)
{
	bool ofs = *ofs_tab;
	struct inode *inode = file_inode(bprm->file);
	struct timespec64 mtime = inode_get_mtime(inode);
	unsigned long size = PAGE_ALIGN(thi - ATRANS_TEXT), cur = 0, s;
	struct atrans_text *t, *old;
	int i, j, k, nt = 0, seg[16];
	loff_t pos;
	ssize_t r = 0;
	void *b;

	if (hhi)
		mutex_lock(&utext_mutex);
	mutex_lock(&text_lock);
	t = text_find(inode, &mtime, size, hhi, ofs);
	if (!t && hhi && utext) {
		mutex_unlock(&text_lock);
		mutex_unlock(&utext_mutex);
		pr_warn_ratelimited("%s: the SRAM text region is another program's\n", bprm->filename);
		return ERR_PTR(-ETXTBSY);
	}
	mutex_unlock(&text_lock);
	if (t)
		goto out;
	t = kzalloc(sizeof(*t), GFP_KERNEL);
	if (!t) {
		t = ERR_PTR(-ENOMEM);
		goto out;
	}
	b = (void *)__get_free_page(GFP_KERNEL);
	if (!b) {
		kfree(t);
		t = ERR_PTR(-ENOMEM);
		goto out;
	}
	t->kva = block_alloc(size);
	if (!t->kva) {
		free_page((unsigned long)b);
		kfree(t);
		t = ERR_PTR(-ENOMEM);
		goto out;
	}
	/* the text segments by address (n <= 16, load_atrans_binary) */
	for (i = 0; i < n && nt < ARRAY_SIZE(seg); i++) {
		if (ph[i].p_type != PT_LOAD || ph[i].p_vaddr < ATRANS_TEXT ||
		    ph[i].p_vaddr >= ATRANS_TEND || !ph[i].p_filesz)
			continue;
		for (j = nt++; j > 0 && ph[seg[j - 1]].p_vaddr > ph[i].p_vaddr; j--)
			seg[j] = seg[j - 1];
		seg[j] = i;
	}
	for (j = 0; j < nt; j++) {
		k = seg[j];
		s = ph[k].p_vaddr - ATRANS_TEXT;
		if (s > cur)
			memset(notrans(t->kva) + cur, 0, s - cur);	/* the gap before it */
		pos = ph[k].p_offset;
		if (j < ARRAY_SIZE(t->seg)) {
			/* where to read it from again, once evicted */
			t->seg[j].off = s;
			t->seg[j].len = ph[k].p_filesz;
			t->seg[j].pos = pos;
		}
		r = text_read(bprm->file, b, t->kva, s, ph[k].p_filesz, &pos);
		if (r != ph[k].p_filesz)
			break;
		cur = max(cur, s + ph[k].p_filesz);
	}
	t->nseg = nt <= ARRAY_SIZE(t->seg) ? nt : 0;	/* 0: never evicted */
	free_page((unsigned long)b);
	/*
	 * The SRAM text, read straight into SRAM (no XIP cache in the way,
	 * so nothing to flush): no process runs from it (utext is NULL, and
	 * only an exec holding utext_mutex sets it). load_atrans_binary
	 * checked its segments lie in [RP2350_SRAM_UTEXT, hhi) and have no
	 * bss; only what they leave uncovered is zeroed.
	 */
	if (hhi && j == nt) {
		unsigned long hcur = RP2350_SRAM_UTEXT;

		nt = 0;
		for (i = 0; i < n && nt < ARRAY_SIZE(seg); i++) {
			if (ph[i].p_type != PT_LOAD || ph[i].p_vaddr < RP2350_SRAM_UTEXT ||
			    ph[i].p_vaddr >= hhi || !ph[i].p_filesz)
				continue;
			for (j = nt++; j > 0 && ph[seg[j - 1]].p_vaddr > ph[i].p_vaddr; j--)
				seg[j] = seg[j - 1];
			seg[j] = i;
		}
		for (j = 0; j < nt; j++) {
			k = seg[j];
			if (ph[k].p_vaddr > hcur)
				memset((void *)hcur, 0, ph[k].p_vaddr - hcur);
			pos = ph[k].p_offset;
			r = kernel_read(bprm->file, (void *)ph[k].p_vaddr, ph[k].p_filesz, &pos);
			if (r != ph[k].p_filesz)
				break;
			hcur = max(hcur, (unsigned long)ph[k].p_vaddr + ph[k].p_filesz);
		}
		if (j == nt) {
			unsigned long hend = min_t(unsigned long, ALIGN(hhi, 32), RP2350_SRAM_UTEXT_END);

			if (hcur < hend)
				memset((void *)hcur, 0, hend - hcur);
		}
	}
	if (j < nt) {
		block_free(t->kva, size);
		kfree(t);
		t = ERR_PTR(r < 0 ? r : -EIO);
		goto out;
	}
	if (cur < size)
		memset(notrans(t->kva) + cur, 0, size - cur);		/* the last page's end */
	if (ofs) {
		/* an offset program's text runs where it is: its text
		 * addresses (literal-pool words) get the displacement once */
		const u32 *site = *ofs_tab;
		u32 d = t->kva - ATRANS_TEXT;

		for (i = 0; i < nsites; i++)
			if (site[i] >= tlo && site[i] + 4 <= thi && !(site[i] & 3))
				*(u32 *)(notrans(t->kva) + (site[i] - ATRANS_TEXT)) += d;
	}
	dsb(sy);
	if (hhi)
		isb();			/* the SRAM text is fetched as written */
	mutex_lock(&text_lock);
	old = text_find(inode, &mtime, size, hhi, ofs);
	if (old) {
		mutex_unlock(&text_lock);
		block_free(t->kva, size);
		kfree(t);
		t = old;
		goto out;
	}
	t->size = size;
	t->hot_end = hhi;
	if (hhi)
		utext = t;
	t->start = tlo;
	t->end = thi;
	t->inode = inode;
	ihold(inode);
	mutex_init(&t->load_mutex);
	if (ofs) {
		/* pinned: never moved (atrans_may_move) nor evicted (no file) */
		t->ofs = true;
		t->ofs_tab = *ofs_tab;
		*ofs_tab = NULL;
		t->ofs_nsites = nsites;
		t->ofs_nwins = nwins;
	} else if (!hhi && t->nseg) {
		t->file = get_file(bprm->file);
	}
	t->isize = i_size_read(inode);
	t->mtime = mtime;
	t->users = 1;
	list_add(&t->list, &texts);
	if (atrans_pool_has(t->kva))
		atrans_pool_own(t->kva, NULL, t);	/* filled: movable from now on */
	st.texts++;
	st.text_bytes += size;
	st.text_loads++;
	mutex_unlock(&text_lock);
out:
	if (hhi)
		mutex_unlock(&utext_mutex);
	/* an evicted text, found: read in again for this new user */
	if (!IS_ERR(t) && !READ_ONCE(t->kva)) {
		int err = text_load(t);

		if (err) {
			text_put(t, false);
			t = ERR_PTR(err);
		}
	}
	return t;
}

static void text_hold(struct atrans_text *t)
{
	mutex_lock(&text_lock);
	t->users++;
	mutex_unlock(&text_lock);
}

/* one user fewer; `out`: it was counted in t->out */
static void text_put(struct atrans_text *t, bool out)
{
	unsigned long flags;

	mutex_lock(&text_lock);
	if (out)
		t->out--;
	if (--t->users) {
		mutex_unlock(&text_lock);
		/* the users left may all be out now. t outlives this without
		 * our reference: nothing sleeps (UP, no preemption) until
		 * text_maybe_evict has load_mutex or has returned, and the
		 * last put waits for load_mutex before it frees t */
		text_maybe_evict(t);
		return;
	}
	list_del(&t->list);
	if (utext == t)
		utext = NULL;		/* nobody runs its SRAM text any more */
	mutex_unlock(&text_lock);
	/* (an eviction under way holds load_mutex: wait it out) */
	mutex_lock(&t->load_mutex);
	mutex_unlock(&t->load_mutex);
	if (t->kva) {
		local_irq_save(flags);
		if (loaded_text == t->kva) {
			/* its lines are clean, and ATRANS7 is next set after a flush */
			writel_relaxed(0, QMI_ATRANS7);
			readl_relaxed(QMI_ATRANS7);
			loaded_text = 0;
		}
		/* an offset text ran at its kva: no line of it may outlive it */
		if (t->ofs)
			xip_flush_all();
		local_irq_restore(flags);
		block_free(t->kva, t->size);
		st.text_bytes -= t->size;
	}
	st.texts--;
	if (t->file)
		fput(t->file);
	iput(t->inode);
	kfree(t->ofs_tab);
	kfree(t);
}

/*
 * Evict t if every user of it is swapped out: no one can run it, and its
 * block goes back to the pool (rp2350_atrans_text_in reads it in again).
 * No lock held but maybe swap_lock and a victim's mmap lock: so a reload
 * under way (which allocates, and may swap) is never waited for here, and
 * the block is freed only once no pool move is under way, as the pool
 * moves a text's block without text_lock.
 */
static void text_maybe_evict(struct atrans_text *t)
{
	unsigned long kva, flags;

	if (!t->file || t->hot_end || !READ_ONCE(t->kva))
		return;
	if (!mutex_trylock(&t->load_mutex))
		return;			/* being read in: a user is back */
	mutex_lock(&text_lock);
	if (!t->users || t->out != t->users || !t->kva) {
		mutex_unlock(&text_lock);
		mutex_unlock(&t->load_mutex);
		return;
	}
	WRITE_ONCE(t->evicting, true);	/* the pool won't start moving it */
	mutex_unlock(&text_lock);
	atrans_pool_sync();		/* nor is a move of it under way */
	mutex_lock(&text_lock);
	kva = t->kva;
	if (t->out != t->users)
		kva = 0;		/* a user came back meanwhile */
	else
		t->kva = 0;
	WRITE_ONCE(t->evicting, false);
	mutex_unlock(&text_lock);
	if (kva) {
		local_irq_save(flags);
		if (loaded_text == kva) {
			writel_relaxed(0, QMI_ATRANS7);
			readl_relaxed(QMI_ATRANS7);
			loaded_text = 0;
		}
		local_irq_restore(flags);
		block_free(kva, t->size);
		st.text_bytes -= t->size;
		st.text_evicts++;
	}
	mutex_unlock(&t->load_mutex);
}

/*
 * Read an evicted text in again from its file, for a user coming back (or
 * a new one, at exec). May sleep and swap others out; no lock held. The
 * file must be as it was: a program changed in place since can't go on.
 */
static int text_load(struct atrans_text *t)
{
	unsigned long kva, cur = 0;
	unsigned int i;
	ssize_t r;
	loff_t pos;
	void *b;
	int err = 0;

	mutex_lock(&t->load_mutex);
	if (t->kva)
		goto out;		/* another user read it in */
	{
		struct timespec64 m = inode_get_mtime(t->inode);

		if (i_size_read(t->inode) != t->isize || !timespec64_equal(&m, &t->mtime)) {
			pr_warn_ratelimited("rp2350-atrans: inode %lu changed since it was run: its text can't be read in again\n",
					    t->inode->i_ino);
			err = -EIO;
			goto out;
		}
	}
	b = (void *)__get_free_page(GFP_KERNEL);
	if (!b) {
		err = -ENOMEM;
		goto out;
	}
	kva = block_alloc(t->size);	/* may swap others out */
	if (!kva) {
		free_page((unsigned long)b);
		err = -ENOMEM;
		goto out;
	}
	for (i = 0; i < t->nseg; i++) {
		if (t->seg[i].off > cur)
			memset(notrans(kva) + cur, 0, t->seg[i].off - cur);
		pos = t->seg[i].pos;
		r = text_read(t->file, b, kva, t->seg[i].off, t->seg[i].len, &pos);
		if (r != t->seg[i].len)
			break;
		cur = max(cur, t->seg[i].off + t->seg[i].len);
	}
	free_page((unsigned long)b);
	if (i < t->nseg) {
		block_free(kva, t->size);
		/* a process being killed is swapped in to die, and the page
		 * cache gives up reading for it (filemap_read): no matter */
		if (fatal_signal_pending(current)) {
			err = -EINTR;
			goto out;
		}
		pr_warn_ratelimited("rp2350-atrans: inode %lu: its text couldn't be read in again\n",
				    t->inode->i_ino);
		err = -EIO;
		goto out;
	}
	if (cur < t->size)
		memset(notrans(kva) + cur, 0, t->size - cur);
	dsb(sy);
	mutex_lock(&text_lock);
	t->kva = kva;
	mutex_unlock(&text_lock);
	if (atrans_pool_has(kva))
		atrans_pool_own(kva, NULL, t);	/* filled: movable from now on */
	st.text_bytes += t->size;
	st.text_reloads++;
out:
	mutex_unlock(&t->load_mutex);
	return err;
}

void rp2350_atrans_text_out(struct mm_struct *mm)
{
	struct rp2350_atrans_mm *a = mm->context.atrans;
	struct atrans_text *t = a ? a->text : NULL;

	if (!t || a->text_out)
		return;
	mutex_lock(&text_lock);
	a->text_out = true;
	t->out++;
	mutex_unlock(&text_lock);
	text_maybe_evict(t);
}

bool rp2350_atrans_text_needs_in(struct mm_struct *mm)
{
	struct rp2350_atrans_mm *a = mm->context.atrans;
	struct atrans_text *t = a ? a->text : NULL;

	return t && (a->text_out || !READ_ONCE(t->kva));
}

int rp2350_atrans_text_in(struct mm_struct *mm)
{
	struct rp2350_atrans_mm *a = mm->context.atrans;
	struct atrans_text *t = a ? a->text : NULL;

	if (!t)
		return 0;
	if (READ_ONCE(a->text_out)) {
		mutex_lock(&text_lock);
		if (a->text_out) {
			a->text_out = false;
			t->out--;
		}
		mutex_unlock(&text_lock);
	}
	return READ_ONCE(t->kva) ? 0 : text_load(t);
}

/* ---- brk, mmap, munmap (hooks in mm/nommu.c) ------------------------------------ */

/*
 * New memory for current's process (brk growth, mmap) is written through
 * the block's uncached alias rather than the window. Through the window,
 * every 8-byte line is first read from PSRAM (write-allocate) and written
 * back later, reads and writes alternating on the QMI (~14 MB/s); uncached
 * stores to sequential addresses go out as one burst (COOLDOWN, up to
 * PAGEBREAK). The window's lines for the range must go first, unwritten
 * (the range is overwritten whole), or a dirty one would land on the new
 * contents later and a clean one would hide them.
 */
#define WIN_DROP_MAX	(32 * 1024UL)	/* more: flush the cache instead */

/*
 * Drop the lines of window [a, b) (8-byte aligned; the block loaded).
 * Invalidate by address costs a maintenance write per 8 bytes, the same
 * as one line of a full set/way pass: past twice the cache, flushing it
 * all (writing back what is dirty) is cheaper.
 */
static void win_drop(unsigned long a, unsigned long b)
{
	volatile u8 *m, *end;
	unsigned long flags;

	if (a >= b)
		return;
	if (b - a > WIN_DROP_MAX) {
		local_irq_save(flags);
		xip_flush_all();
		local_irq_restore(flags);
		return;
	}
	m = (volatile u8 *)(XIP_MAINT + (a - XIP_CACHED) + XIP_OP_INVAL_ADDR);
	end = m + (b - a);
	for (; m + 8 * XIP_LINE <= end; m += 8 * XIP_LINE) {
		m[0 * XIP_LINE] = 0; m[1 * XIP_LINE] = 0; m[2 * XIP_LINE] = 0; m[3 * XIP_LINE] = 0;
		m[4 * XIP_LINE] = 0; m[5 * XIP_LINE] = 0; m[6 * XIP_LINE] = 0; m[7 * XIP_LINE] = 0;
	}
	for (; m < end; m += XIP_LINE)
		*m = 0;
	dsb(sy);
}

/* the uncached alias of window address addr of mm's block */
static inline void *win_nc(struct mm_struct *mm, unsigned long addr)
{
	return notrans(mm->context.atrans_kva) + (addr - ATRANS_WINDOW);
}

/*
 * Zero [addr, addr + len) of current's window, through the uncached alias;
 * the partial lines at either end (unaligned brk) through the window. No
 * line of the block lies at or above `clean` (atrans_grow), so only what
 * is below it is dropped. mmap lock held, nothing sleeps.
 */
static void win_zero(struct mm_struct *mm, unsigned long addr, unsigned long len,
		     unsigned long clean)
{
	unsigned long end = addr + len, a = ALIGN(addr, XIP_LINE), b = end & ~(XIP_LINE - 1UL);

	if (!len)
		return;
	if (mm_ofs(mm)) {
		/*
		 * No window: the edges through the kva (cached, coherent with
		 * the process), the whole lines through the uncached alias once
		 * whatever lines the kva has there are dropped. A memset through
		 * the cache would fetch each line from PSRAM before writing it
		 * back: three times the PSRAM traffic, and brk 3.6x slower.
		 */
		unsigned long d = mm->context.atrans_kva - ATRANS_WINDOW;

		if (a >= b) {
			memset((void *)(addr + d), 0, len);
			return;
		}
		memset((void *)(addr + d), 0, a - addr);
		memset((void *)(b + d), 0, end - b);
		win_drop(a + d, min(b, max(a, clean)) + d);
		memset(win_nc(mm, a), 0, b - a);
		dsb(sy);
		return;
	}
	ensure_loaded(mm);	/* (it is: the edges go through the window) */
	if (a >= b) {
		memset((void *)addr, 0, len);
		return;
	}
	memset((void *)addr, 0, a - addr);
	memset((void *)b, 0, end - b);
	win_drop(a, min(b, max(a, clean)));
	memset(win_nc(mm, a), 0, b - a);
	dsb(sy);		/* in PSRAM before the window reads it */
}

/*
 * mmap of a file: read len bytes from pos into window addr (page aligned),
 * through a bounce page and the uncached alias; lines at or above `clean`
 * need no dropping while no sibling thread shares mm. Drops lines only
 * after each read succeeds, so a failed first read leaves MAP_FIXED's
 * existing pages intact and a sibling thread running during kernel_read's
 * sleep can't leave stale lines behind. Returns the bytes read, or an
 * error. kernel_read sleeps, but the block stays put: its mmap lock is
 * held, so the pool doesn't move it and swap leaves it.
 */
static ssize_t win_read(struct mm_struct *mm, struct file *file, unsigned long addr,
			unsigned long len, loff_t pos, unsigned long clean)
{
	ssize_t r = 0, done = 0;
	void *b = (void *)__get_free_page(GFP_KERNEL);

	if (!b)
		return -ENOMEM;
	while ((unsigned long)done < len) {
		unsigned long a, e, c;

		r = kernel_read(file, b, min_t(unsigned long, len - done, PAGE_SIZE), &pos);
		if (r <= 0)
			break;
		a = (addr + done) & ~(XIP_LINE - 1UL);
		e = ALIGN(addr + done + r, XIP_LINE);
		c = atomic_read(&mm->mm_users) == 1 ? clean : ATRANS_WEND;
		if (mm_ofs(mm)) {
			/* no window: drop the kva's lines, as win_zero */
			unsigned long d = mm->context.atrans_kva - ATRANS_WINDOW;

			win_drop(a + d, min(e, max(a, c)) + d);
		} else {
			ensure_loaded(mm);
			win_drop(a, min(e, max(a, c)));
		}
		memcpy(win_nc(mm, addr + done), b, r);
		done += r;
	}
	dsb(sy);
	free_page((unsigned long)b);
	return r < 0 ? r : done;
}

unsigned long rp2350_atrans_brk(struct mm_struct *mm, unsigned long brk)
{
	unsigned long ret, clean = ATRANS_WEND;

	if (mmap_write_lock_killable(mm))
		return mm->brk;
	ret = mm->brk;
	if (atrans_self_in(mm, ATRANS_SWIN_LOCKED))
		goto out;		/* swapped out while waiting for the lock: no room */
	if (brk < mm->start_brk || brk > mm->context.end_brk)
		goto out;
	if (brk > ATRANS_WINDOW + mm->context.atrans_size &&
	    atrans_grow(mm, brk - ATRANS_WINDOW, &clean))
		goto out;
	if (brk > mm->brk)
		win_zero(mm, mm->brk, brk - mm->brk, clean);	/* may reuse unmapped pages */
	ret = mm->brk;
	mm->brk = brk;
	if (brk < ret)
		atrans_maybe_shrink(mm);
	ret = brk;
out:
	mmap_write_unlock(mm);
	return ret;
}

/*
 * Where mmap puts pages: 0, the highest free run of the block (room for brk
 * to grow); 1, the lowest free run from ATRANS_BRKROOM above brk, so that
 * the mapped pages stay packed low, the block's top stays free to shrink,
 * and a fork child (which needs the block up to the highest mapped page)
 * stays small. /sys/module/rp2350_atrans/parameters/mmap_low.
 */
static int mmap_low = 1;
module_param(mmap_low, int, 0644);
#define ATRANS_BRKROOM	(8 * 1024UL)

/* lowest run of n clear bits in [lo, hi), or -1 */
static long find_run_low(unsigned long *map, unsigned long lo, unsigned long hi, unsigned long n)
{
	unsigned long i, z;

	for (i = lo; i + n <= hi; i = z + 1) {
		i = find_next_zero_bit(map, hi, i);
		if (i + n > hi)
			return -1;
		z = find_next_bit(map, i + n, i);
		if (z >= i + n)
			return i;
	}
	return -1;
}

/* highest run of n clear bits in [lo, hi), or -1 */
static long find_run(unsigned long *map, unsigned long lo, unsigned long hi, unsigned long n)
{
	unsigned long first, i;

	if (hi < lo + n)
		return -1;
	first = hi - n;
	for (;;) {
		i = find_next_bit(map, first + n, first);
		if (i >= first + n)
			return first;
		if (i < lo + n)
			return -1;
		first = i - n;
	}
}

/*
 * mmap for ATRANS processes (do_mmap hook, mmap lock held for writing;
 * current is the process, so the window shows its block). Pages come from
 * [page above brk, block top), highest free run first; if there is none
 * the block grows. They are zeroed or filled from the file: every mapping
 * is a private copy. prot is not enforced (one MPU region covers the
 * block). Writable MAP_SHARED is refused: it could not stay shared across
 * fork.
 */
unsigned long rp2350_atrans_mmap(struct file *file, unsigned long addr, unsigned long len,
				 unsigned long prot, unsigned long flags, unsigned long pgoff)
{
	struct mm_struct *mm = current->mm;
	struct rp2350_atrans_mm *a = mm->context.atrans;
	unsigned long lo = (PAGE_ALIGN(mm->brk) - ATRANS_WINDOW) >> PAGE_SHIFT, n, t;
	unsigned long clean = ATRANS_WEND;
	long first;
	ssize_t got = 0;
	unsigned long dev;

	/* a device that maps directly (/dev/pioN): rp2350-atrans-dev.c */
	dev = rp2350_atrans_dev_mmap(file, len, prot, flags, pgoff);
	if (dev != (unsigned long)-ENOSYS)
		return dev;
	if (atrans_self_in(mm, ATRANS_SWIN_LOCKED))
		return -ENOMEM;
	if (!len || (flags & MAP_TYPE) == MAP_SHARED_VALIDATE)
		return -EINVAL;
	if ((flags & MAP_TYPE) == MAP_SHARED && (prot & PROT_WRITE))
		return -EINVAL;
	if (len > ATRANS_MAX)
		return -ENOMEM;
	len = PAGE_ALIGN(len);
	n = len >> PAGE_SHIFT;

	if (flags & MAP_FIXED) {
		if (addr & ~PAGE_MASK)
			return -EINVAL;
		if (addr < ATRANS_WINDOW + (lo << PAGE_SHIFT) || addr - ATRANS_WINDOW > ATRANS_MAX - len)
			return -ENOMEM;
		first = (addr - ATRANS_WINDOW) >> PAGE_SHIFT;
		if (addr + len > ATRANS_WINDOW + mm->context.atrans_size &&
		    atrans_grow(mm, addr + len - ATRANS_WINDOW, &clean))
			return -ENOMEM;
	} else if (mmap_low) {
		unsigned long lo2 = lo + (ATRANS_BRKROOM >> PAGE_SHIFT);

		first = find_run_low(a->map, lo2, mm->context.atrans_size >> PAGE_SHIFT, n);
		if (first < 0) {
			/* grow: the free pages at the old top plus new ones */
			t = max(lo2, mm->context.atrans_size >> PAGE_SHIFT);
			while (t > lo2 && !test_bit(t - 1, a->map))
				t--;
			if (t + n > ATRANS_PAGES || atrans_grow(mm, (t + n) << PAGE_SHIFT, &clean))
				return -ENOMEM;
			first = find_run_low(a->map, lo2, mm->context.atrans_size >> PAGE_SHIFT, n);
			if (first < 0)
				return -ENOMEM;
		}
	} else {
		first = find_run(a->map, lo, mm->context.atrans_size >> PAGE_SHIFT, n);
		if (first < 0) {
			/* grow: the free pages at the old top plus new ones */
			t = max(lo, mm->context.atrans_size >> PAGE_SHIFT);
			while (t > lo && !test_bit(t - 1, a->map))
				t--;
			if (t + n > ATRANS_PAGES || atrans_grow(mm, (t + n) << PAGE_SHIFT, &clean))
				return -ENOMEM;
			first = find_run(a->map, lo, mm->context.atrans_size >> PAGE_SHIFT, n);
			if (first < 0)
				return -ENOMEM;
		}
	}
	addr = ATRANS_WINDOW + ((unsigned long)first << PAGE_SHIFT);
	if (file) {
		got = win_read(mm, file, addr, len, (loff_t)pgoff << PAGE_SHIFT, clean);
		if (got < 0)
			return got;
		if (atomic_read(&mm->mm_users) != 1)
			clean = ATRANS_WEND;	/* a sibling thread may have cached lines */
	}
	win_zero(mm, addr + got, len - got, clean);	/* past the file's end */
	bitmap_set(a->map, first, n);
	set_end_brk(mm);
	st.mmaps++;
	return addr;
}

/*
 * mremap for ATRANS processes (do_mremap hook, mmap lock held for writing;
 * current is the process). musl's realloc calls it for chunks of 128 KiB
 * and up. Without it, each such realloc was malloc, copy and free: a
 * buffer growing by doubling left behind it a trail of holes, each too
 * small for the next size, and the block ended up about twice what was in
 * use. Shrinking frees the tail in place. Growing tries, in order:
 *  - the free pages above, inside the block;
 *  - with MREMAP_MAYMOVE, the free run around the pages, moving them down
 *    into it (memmove);
 *  - the lowest free run elsewhere in the block, as mmap places pages;
 *  - growing the block: in place when the run reaches the block's top,
 *    else at the top as mmap would.
 * The new pages are zeroed. The process's own threads see the pages move
 * as they would see realloc's copy: the caller owns them.
 */
unsigned long rp2350_atrans_mremap(unsigned long addr, unsigned long old_len,
				   unsigned long new_len, unsigned long flags)
{
	struct mm_struct *mm = current->mm;
	struct rp2350_atrans_mm *a = mm->context.atrans;
	unsigned long lo = (PAGE_ALIGN(mm->brk) - ATRANS_WINDOW) >> PAGE_SHIFT;
	unsigned long lo2 = lo + (ATRANS_BRKROOM >> PAGE_SHIFT);
	unsigned long top = mm->context.atrans_size >> PAGE_SHIFT;
	unsigned long first, on, nn, up, down, clean = ATRANS_WEND;
	long to;

	if (atrans_self_in(mm, ATRANS_SWIN_LOCKED))
		return -ENOMEM;
	if (flags & ~MREMAP_MAYMOVE)
		return -EINVAL;
	old_len = PAGE_ALIGN(old_len);
	new_len = PAGE_ALIGN(new_len);
	if (!old_len || !new_len || offset_in_page(addr))
		return -EINVAL;
	if (addr < ATRANS_WINDOW + (lo << PAGE_SHIFT) || addr - ATRANS_WINDOW > ATRANS_MAX - old_len ||
	    new_len > ATRANS_MAX)
		return -EFAULT;
	first = (addr - ATRANS_WINDOW) >> PAGE_SHIFT;
	on = old_len >> PAGE_SHIFT;
	nn = new_len >> PAGE_SHIFT;
	if (first + on > top || find_next_zero_bit(a->map, first + on, first) < first + on)
		return -EFAULT;		/* not all mapped */
	if (nn <= on) {
		if (nn < on) {
			bitmap_clear(a->map, first + nn, on - nn);
			set_end_brk(mm);
			atrans_maybe_shrink(mm);
		}
		st.mremaps++;
		return addr;
	}

	/* the free pages above (in the block) and below (down to lo2) */
	up = find_next_bit(a->map, top, first + on) - (first + on);
	for (down = 0; first - down > lo2 && !test_bit(first - down - 1, a->map); down++)
		;
	if (up >= nn - on) {
		to = first;
	} else if (!(flags & MREMAP_MAYMOVE)) {
		if (first + on + up < top || first + nn > ATRANS_PAGES ||
		    atrans_grow(mm, (first + nn) << PAGE_SHIFT, &clean))
			return -ENOMEM;
		to = first;
	} else if (down + on + up >= nn) {
		to = first - down;
	} else {
		to = find_run_low(a->map, lo2, top, nn);
		if (to < 0) {
			/* grow: the free run that reaches the old top, plus new pages */
			unsigned long t = max(lo2, top);

			while (t > lo2 && !test_bit(t - 1, a->map))
				t--;
			if (t == first + on)
				t = first - down;	/* that run is ours, with the pages below */
			if (t + nn > ATRANS_PAGES || atrans_grow(mm, (t + nn) << PAGE_SHIFT, &clean))
				return -ENOMEM;
			to = t;
		}
	}
	ensure_loaded(mm);
	if (to != first) {
		unsigned long dst = ATRANS_WINDOW + ((unsigned long)to << PAGE_SHIFT);

		/* through the window: its lines of either range stay right
		 * (an offset process's block: through its kva) */
		if (mm_ofs(mm))
			memmove((void *)(mm->context.atrans_kva + dst - ATRANS_WINDOW),
				(void *)(mm->context.atrans_kva + addr - ATRANS_WINDOW), old_len);
		else
			memmove((void *)dst, (void *)addr, old_len);
		bitmap_clear(a->map, first, on);
		addr = dst;
		clean = ATRANS_WEND;	/* the copy read lines of the old range */
	}
	win_zero(mm, addr + old_len, new_len - old_len, clean);
	bitmap_set(a->map, to, nn);
	set_end_brk(mm);
	if (to != first)
		atrans_maybe_shrink(mm);
	st.mremaps++;
	return addr;
}

int rp2350_atrans_munmap(struct mm_struct *mm, unsigned long start, size_t len)
{
	struct rp2350_atrans_mm *a = mm->context.atrans;
	unsigned long first, last, end;

	if ((start & ~PAGE_MASK) || !len)
		return -EINVAL;
	if (rp2350_atrans_dev_munmap(mm, start, len))
		return 0;
	if (mm == current->mm && atrans_self_in(mm, ATRANS_SWIN_LOCKED))
		return -ENOMEM;
	end = PAGE_ALIGN(start + len);
	if (end <= start)
		return -EINVAL;
	if (start >= ATRANS_WEND || end <= ATRANS_WINDOW)
		return 0;			/* nothing of ours there: not an error */
	first = start < ATRANS_WINDOW ? 0 : (start - ATRANS_WINDOW) >> PAGE_SHIFT;
	last = min(ATRANS_PAGES, (end - ATRANS_WINDOW) >> PAGE_SHIFT);
	bitmap_clear(a->map, first, last - first);
	set_end_brk(mm);
	st.munmaps++;
	atrans_maybe_shrink(mm);
	return 0;
}

/* ---- fork, exit (hooks in kernel/fork.c and mm/nommu.c) ---------------------- */

/*
 * dup_mmap (nommu) for clone() without CLONE_VM. ATRANS processes get a
 * copy of their block. Stock nommu would give a plain nommu process an
 * empty mm while it keeps running in the parent's memory: refuse that.
 */
int rp2350_atrans_dup(struct mm_struct *oldmm, struct mm_struct *mm)
{
	struct rp2350_atrans_mm *a;
	unsigned long kva, used, size, n;
	unsigned int prev;
	u32 c0, c;

	/* dup_mm copied the parent's mm, context and counters included */
	mm->context.atrans_kva = 0;
	mm->context.atrans_size = 0;
	mm->context.atrans = NULL;
	mm->total_vm = 0;
	if (oldmm != current->mm)
		return -EINVAL;
	/* Hold oldmm->mmap_lock for write so no sibling thread mutates brk/mmap
	 * or pins oldmm while TIF_ATRANS_LOCKED lets compaction move oldmm's block. */
	mmap_write_lock(oldmm);
	/* swapped out while fork slept (allocating, or waiting for mmap_lock) */
	if (atrans_self_in(oldmm, ATRANS_SWIN_LOCKED)) {
		mmap_write_unlock(oldmm);
		return -ENOMEM;
	}
	if (!oldmm->context.atrans_kva) {
		mmap_write_unlock(oldmm);
		return -EINVAL;
	}
	/*
	 * From here on the parent copies from its window, and anything that
	 * sleeps (kmemdup's reclaim too) would let another task's reclaim
	 * swap it out: a compressed swap-out commits at once, and copy_used
	 * would read an empty window. So not a victim until the copy is made
	 * (the pool may move its block meanwhile: that repoints the window).
	 */
	prev = atrans_alloc_begin(true);
	a = kmemdup(oldmm->context.atrans, sizeof(*a), GFP_KERNEL);
	if (!a) {
		atrans_alloc_end(prev);
		mmap_write_unlock(oldmm);
		return -ENOMEM;
	}
	/*
	 * Not the parent's swap record: a parent that woke during its own
	 * swap-out (CANCEL) runs, and may fork, while the write is still in
	 * flight; swap-out then frees that record. A child holding it would
	 * free it again at exit and clear swap slots another process owns by
	 * then, and its hook would read the freed record at every resume.
	 */
	a->swap = NULL;
	a->keep = NULL;			/* (its swap slots are the parent's) */
	a->text_out = false;
	a->zkey = 0;
	if (a->text)
		text_hold(a->text);		/* shared, not copied */
	rp2350_atrans_dev_dup(a);		/* the same device ranges */
	mm->context.atrans = a;			/* exit_mmap frees it on failure */
	used = used_top(oldmm);
	{
		unsigned long sp = user_wsp(oldmm, current_pt_regs());

		if (sp > used && sp <= ATRANS_WINDOW + oldmm->context.atrans_size)
			used = PAGE_ALIGN(sp);
	}
	used -= ATRANS_WINDOW;
	size = min(oldmm->context.atrans_size, PAGE_ALIGN(used + ATRANS_SLACK));
	kva = block_alloc(size);
	if (!kva && size > used)
		kva = block_alloc(size = used);
	if (!kva) {
		atrans_alloc_end(prev);
		mmap_write_unlock(oldmm);
		pr_info_ratelimited("rp2350-atrans: %s[%d] fork: no %lu KiB block\n",
				    current->comm, task_pid_nr(current), size >> 10);
		return -ENOMEM;
	}
	ensure_loaded(oldmm);
	c0 = cycles();
	n = copy_used(oldmm, kva, user_wsp(oldmm, current_pt_regs()));
	atrans_alloc_end(prev);
	mmap_write_unlock(oldmm);
	set_block(mm, kva, size);
	if (atrans_pool_has(kva))
		atrans_pool_own(kva, mm, NULL);
	c = cycles() - c0;
	st.forks++;
	st.fork_bytes += n;
	st.fork_cycles += c;
	if (c > st.fork_max)
		st.fork_max = c;
	return 0;
}

void rp2350_atrans_exit(struct mm_struct *mm)
{
	struct rp2350_atrans_mm *a = mm->context.atrans;
	unsigned long kva = mm->context.atrans_kva, flags;

	if (kva) {
		local_irq_save(flags);
		if (loaded == kva) {
			/* write back before the block is freed: a dirty line
			 * evicted later would land in whoever gets it next */
			xip_flush_all();
			atrans_map(0, 0);
		} else if (a && a->ofs) {
			xip_flush_all();	/* its lines are under the kva */
			st.ofs_flushes++;
		}
		local_irq_restore(flags);
		block_free(kva, mm->context.atrans_size);
		set_block(mm, 0, 0);
	}
	if (a) {
		/* the swap slots (a->swap), while mm->context.atrans is still set */
		rp2350_atrans_swap_exit(mm);
		mm->context.atrans = NULL;
		if (a->text)
			text_put(a->text, a->text_out);
		rp2350_atrans_dev_exit(a);
		/* the text's and swap's counts too (an FDPIC mm's are its
		 * mappings', which exit_mmap takes off as it unmaps them) */
		atrans_rss_set(mm, MM_ANONPAGES, 0);
		atrans_rss_set(mm, MM_FILEPAGES, 0);
		atrans_rss_set(mm, MM_SWAPENTS, 0);
		st.exits++;
	}
	kfree(a);
}

/* ---- other processes' memory: /proc/<pid>/cmdline, environ, mem, ptrace ---- */

/* __access_remote_vm hook (mm/nommu.c): through the window if the block is
 * loaded (its lines may be dirty), else through the uncached alias. */
int rp2350_atrans_access(struct mm_struct *mm, unsigned long addr, void *buf, int len, int write)
{
	unsigned long kva, size;
	void *p;

	if (mmap_read_lock_killable(mm))
		return 0;
	kva = mm->context.atrans_kva;
	size = mm->context.atrans_size;
	if (len > 0 && !write && mm_hsize(mm) && addr >= RP2350_SRAM_UTEXT &&
	    addr < RP2350_SRAM_UTEXT + mm_hsize(mm)) {
		len = min_t(unsigned long, len, RP2350_SRAM_UTEXT + mm_hsize(mm) - addr);
		memcpy(buf, (const void *)addr, len);
	} else if (!kva && mm->context.atrans && !(mm_tsize(mm) && addr >= ATRANS_TEXT)) {
		len = rp2350_atrans_swap_access(mm, addr, buf, len, write);	/* swapped out */
	} else if (len > 0 && !write && mm_tsize(mm) && addr >= ATRANS_TEXT &&
	    addr < ATRANS_TEXT + mm_tsize(mm)) {
		/* text is never dirty in the cache: read its block uncached */
		struct atrans_text *t = mm->context.atrans->text;
		/* read once: nothing below sleeps (UP, no preemption), so no
		 * eviction or pool move of the block runs during the copy */
		unsigned long tkva = READ_ONCE(t->kva);

		len = min_t(unsigned long, len, ATRANS_TEXT + t->size - addr);
		if (tkva)
			memcpy(buf, notrans(tkva) + (addr - ATRANS_TEXT), len);
		else
			len = 0;	/* evicted: all its users are swapped out */
	} else if (!kva || len <= 0 || addr < ATRANS_WINDOW + (write ? ATRANS_TPSIZE : 0) ||
	    addr >= ATRANS_WINDOW + size) {
		len = 0;
	} else {
		len = min_t(unsigned long, len, ATRANS_WINDOW + size - addr);
		/* nothing below sleeps, so the window keeps showing what it shows;
		 * an offset process's block through its kva (its lines are there) */
		p = mm_ofs(mm) ? (void *)(kva + addr - ATRANS_WINDOW) :
		    kva == loaded ? (void *)addr : notrans(kva) + (addr - ATRANS_WINDOW);
		if (write)
			memcpy(p, buf, len);
		else
			memcpy(buf, p, len);
	}
	mmap_read_unlock(mm);
	return len;
}

/* /proc/<pid>/maps (fs/proc/task_nommu.c hook), mmap lock held */
static void map_line(struct seq_file *m, unsigned long s, unsigned long e, const char *perm,
		     struct file *f, const char *name)
{
	if (s >= e)
		return;
	seq_printf(m, "%08lx-%08lx %s 00000000 00:00 0", s, e, perm);
	if (f) {
		seq_pad(m, ' ');
		seq_file_path(m, f, "\n");
	} else if (name) {
		seq_pad(m, ' ');
		seq_puts(m, name);
	}
	seq_putc(m, '\n');
}

int rp2350_atrans_show_maps(struct seq_file *m, struct mm_struct *mm)
{
	struct rp2350_atrans_mm *a = mm->context.atrans;
	unsigned long top = ATRANS_WINDOW + mm->context.atrans_size;
	struct file *exe;
	unsigned int rs, re;

	if (!a)
		return 0;
	exe = get_mm_exe_file(mm);
	map_line(m, ATRANS_WINDOW, a->stack_top, "rw-p", NULL, "[stack]");
	map_line(m, a->stack_top, mm->start_brk, a->text ? "rw-p" : "rwxp", exe, NULL);
	map_line(m, mm->start_brk, PAGE_ALIGN(mm->brk), "rw-p", NULL, "[heap]");
	for_each_set_bitrange(rs, re, a->map, ATRANS_PAGES)
		map_line(m, ATRANS_WINDOW + ((unsigned long)rs << PAGE_SHIFT),
			 ATRANS_WINDOW + ((unsigned long)re << PAGE_SHIFT), "rw-p", NULL, NULL);
	seq_printf(m, "%08lx-%08lx ---p 00000000 00:00 0", top, ATRANS_WEND);
	seq_pad(m, ' ');
	if (mm->context.atrans_kva)
		seq_printf(m, "[block %#lx, %lu KiB]\n", mm->context.atrans_kva - CONFIG_DRAM_BASE,
			   mm->context.atrans_size >> 10);
	else
		seq_puts(m, "[swapped out]\n");
	if (a->text) {
		map_line(m, a->text->start & PAGE_MASK, a->text->end, "r-xs", exe, NULL);
		seq_printf(m, "%08lx-%08lx ---p 00000000 00:00 0", ATRANS_TEXT + a->text->size,
			   ATRANS_TEND);
		seq_pad(m, ' ');
		if (a->text->kva)
			seq_printf(m, "[text %#lx, %lu KiB, %d users]\n",
				   a->text->kva - CONFIG_DRAM_BASE,
				   a->text->size >> 10, a->text->users);
		else
			seq_printf(m, "[text evicted, %lu KiB, %d users]\n",
				   a->text->size >> 10, a->text->users);
		if (a->text->hot_end) {
			/* the SRAM text (from the file, like the text window),
			 * then the rest of its region, as for the text window */
			map_line(m, RP2350_SRAM_UTEXT, a->text->hot_end, "r-xs", exe, NULL);
			seq_printf(m, "%08lx-%08lx ---p 00000000 00:00 0", a->text->hot_end,
				   RP2350_SRAM_UTEXT_END);
			seq_pad(m, ' ');
			seq_printf(m, "[sram text, %lu KiB]\n",
				   (a->text->hot_end - RP2350_SRAM_UTEXT + 1023) >> 10);
		}
	}
	rp2350_atrans_dev_show(m, mm);
	if (exe)
		fput(exe);
	return 0;
}

/* data plus text; a swapped-out process keeps the size its block had */
unsigned long rp2350_atrans_vsize(struct mm_struct *mm)
{
	return (mm->total_vm << PAGE_SHIFT) + mm_tsize(mm);
}

/* /proc/<pid>/statm and status (fs/proc/rp2350-task.inc): text and data in
 * pages, the data the block's size, resident or swapped out */
void rp2350_atrans_statm(struct mm_struct *mm, unsigned long *text, unsigned long *data)
{
	*text = mm_tsize(mm) >> PAGE_SHIFT;
	*data = mm->total_vm;
}

/* si_meminfo(), si_mem_available() (mm/show_mem.c): the pool's free space
 * is free memory, though the page allocator doesn't count it */
unsigned long rp2350_atrans_free_pages(void)
{
	return atrans_pool_free_bytes() >> PAGE_SHIFT;
}

/* si_meminfo(): the high pool is RAM the page allocator doesn't know of */
unsigned long rp2350_atrans_total_pages(void)
{
	return atrans_pool_high_size() >> PAGE_SHIFT;
}

/* the end of /proc/meminfo */
void arch_report_meminfo(struct seq_file *m)
{
	seq_printf(m, "ATransPool:     %8lu kB\n", atrans_pool_size() >> 10);
	seq_printf(m, "ATransPoolFree: %8lu kB\n", atrans_pool_free_bytes() >> 10);
	seq_printf(m, "ATransBlocks:   %8lu kB\n", READ_ONCE(st.live_bytes) >> 10);
	seq_printf(m, "ATransText:     %8lu kB\n", READ_ONCE(st.text_bytes) >> 10);
}

/* ---- loader: static ELF linked in the window --------------------------------- */

static struct linux_binfmt atrans_format;

#define AUXV_N	20

/*
 * Below the strings (argv, envp, the file name; transfer_args_to_stack put
 * them under stack_top): AT_RANDOM bytes, a copy of the program headers if
 * no PT_LOAD holds them, then argc, argv, envp and auxv, sp 8-aligned.
 */
static int atrans_tables(struct linux_binprm *bprm, struct mm_struct *mm,
			 struct elf32_hdr *eh, struct elf32_phdr *ph, unsigned long phdr_va)
{
	unsigned long auxv[AUXV_N * 2], *av = auxv, rnd, sp = mm->start_stack;
	char __user *p = (char __user *)mm->start_stack;
	unsigned long __user *u;
	u8 rbytes[16];
	long i, len, n;

	sp &= ~15UL;
	sp -= sizeof(rbytes);
	rnd = sp;
	get_random_bytes(rbytes, sizeof(rbytes));
	if (copy_to_user((void __user *)rnd, rbytes, sizeof(rbytes)))
		return -EFAULT;
	if (!phdr_va) {
		sp -= eh->e_phnum * sizeof(*ph);
		sp &= ~7UL;
		phdr_va = sp;
		if (copy_to_user((void __user *)phdr_va, ph, eh->e_phnum * sizeof(*ph)))
			return -EFAULT;
	}

#define AUX(t, v) do { *av++ = (t); *av++ = (v); } while (0)
	AUX(AT_PAGESZ, PAGE_SIZE);
	AUX(AT_PHDR, phdr_va);
	AUX(AT_PHENT, sizeof(*ph));
	AUX(AT_PHNUM, eh->e_phnum);
	AUX(AT_BASE, 0);
	AUX(AT_FLAGS, 0);
	AUX(AT_ENTRY, eh->e_entry);
	AUX(AT_HWCAP, 0);
	AUX(AT_CLKTCK, CLOCKS_PER_SEC);
	AUX(AT_UID, from_kuid_munged(current_user_ns(), current_uid()));
	AUX(AT_EUID, from_kuid_munged(current_user_ns(), current_euid()));
	AUX(AT_GID, from_kgid_munged(current_user_ns(), current_gid()));
	AUX(AT_EGID, from_kgid_munged(current_user_ns(), current_egid()));
	AUX(AT_SECURE, bprm->secureexec);
	AUX(AT_RANDOM, rnd);
	AUX(AT_EXECFN, bprm->exec);
	AUX(AT_NULL, 0);
#undef AUX
	n = av - auxv;

	sp -= (1 + bprm->argc + 1 + bprm->envc + 1 + n) * sizeof(long);
	sp &= ~7UL;
	if (sp < ATRANS_WINDOW + ATRANS_TPSIZE + 1024)
		return -E2BIG;
	mm->start_stack = sp;
	u = (unsigned long __user *)sp;

	if (put_user(bprm->argc, u++))
		return -EFAULT;
	mm->arg_start = (unsigned long)p;
	for (i = bprm->argc; i > 0; i--) {
		if (put_user((unsigned long)p, u++))
			return -EFAULT;
		len = strnlen_user(p, MAX_ARG_STRLEN);
		if (!len || len > MAX_ARG_STRLEN)
			return -EINVAL;
		p += len;
	}
	if (put_user(0, u++))
		return -EFAULT;
	mm->arg_end = mm->env_start = (unsigned long)p;
	for (i = bprm->envc; i > 0; i--) {
		if (put_user((unsigned long)p, u++))
			return -EFAULT;
		len = strnlen_user(p, MAX_ARG_STRLEN);
		if (!len || len > MAX_ARG_STRLEN)
			return -EINVAL;
		p += len;
	}
	if (put_user(0, u++))
		return -EFAULT;
	mm->env_end = (unsigned long)p;
	if (copy_to_user(u, auxv, n * sizeof(long)))
		return -EFAULT;
	return 0;
}

/*
 * An offset program's table (offset-postlink.py), from the section of type
 * SHT_OFFSET_REL: NULL if it has none, else the sites and windows
 * (kmalloc'd), or an error pointer.
 */
static u32 *ofs_table(struct linux_binprm *bprm, struct elf32_hdr *eh, unsigned int *nsites,
		      unsigned int *nwins)
{
	struct elf32_shdr sh;
	u32 hdr[5], *tab;
	size_t len;
	loff_t pos;
	int i;

	if (!eh->e_shoff || eh->e_shentsize != sizeof(sh) || eh->e_shnum > 128)
		return NULL;
	for (i = 0; i < eh->e_shnum; i++) {
		pos = eh->e_shoff + i * sizeof(sh);
		if (kernel_read(bprm->file, &sh, sizeof(sh), &pos) != sizeof(sh))
			return ERR_PTR(-EIO);
		if (sh.sh_type == SHT_OFFSET_REL)
			break;
	}
	if (i == eh->e_shnum)
		return NULL;
	pos = sh.sh_offset;
	if (sh.sh_size < sizeof(hdr) || sh.sh_size > 1024 * 1024 ||
	    kernel_read(bprm->file, hdr, sizeof(hdr), &pos) != sizeof(hdr) || hdr[0] != OFS_MAGIC ||
	    hdr[1] > 256 * 1024 || hdr[4] > 64 * 1024 ||
	    sizeof(hdr) + 4 * hdr[1] + 12 * hdr[4] != sh.sh_size)
		return ERR_PTR(-ENOEXEC);
	len = 4 * hdr[1] + 12 * hdr[4];
	tab = kmalloc(len ?: 4, GFP_KERNEL);
	if (!tab)
		return ERR_PTR(-ENOMEM);
	if (kernel_read(bprm->file, tab, len, &pos) != len) {
		kfree(tab);
		return ERR_PTR(-EIO);
	}
	*nsites = hdr[1];
	*nwins = hdr[4];
	return tab;
}

/*
 * The new program is loaded (through the window, as an ATRANS one) and
 * becomes an offset process: what the loader wrote goes to PSRAM and no
 * line stays under its kva, the window is emptied for good, and it starts
 * with pc in its relocated text, sp absolute and r9 its base.
 */
static void ofs_enter(struct mm_struct *mm)
{
	struct pt_regs *regs = current_pt_regs();
	struct atrans_text *t = mm->context.atrans->text;
	unsigned long flags, kva = mm->context.atrans_kva;

	local_irq_save(flags);
	xip_flush_all();
	atrans_map(0, 0);
	writel_relaxed(0, QMI_ATRANS7);
	readl_relaxed(QMI_ATRANS7);
	loaded_text = 0;
	mm->context.atrans->ofs = true;
	local_irq_restore(flags);
	regs->ARM_pc += t->kva - ATRANS_TEXT;
	regs->ARM_r9 = kva - ATRANS_WINDOW;
	regs->ARM_sp += kva - ATRANS_WINDOW;
	ofs_load(mm);
	st.ofs_execs++;
}

static int load_atrans_binary(struct linux_binprm *bprm)
{
	struct elf32_hdr *eh = (struct elf32_hdr *)bprm->buf;
	struct elf32_phdr *ph = NULL;
	unsigned long lo = ATRANS_WEND, hi = 0, tlo = ATRANS_TEND, thi = 0, hhi = 0, phdr_va = 0;
	unsigned long size, kva;
	struct rp2350_atrans_mm *a;
	struct atrans_text *t;
	struct mm_struct *mm;
	loff_t pos;
	unsigned int prev, nsites = 0, nwins = 0;
	u32 *ofs_tab = NULL;
	int i, ret;

	if (memcmp(eh->e_ident, ELFMAG, SELFMAG) || eh->e_ident[EI_CLASS] != ELFCLASS32 ||
	    eh->e_ident[EI_DATA] != ELFDATA2LSB || eh->e_type != ET_EXEC ||
	    eh->e_machine != EM_ARM || eh->e_phentsize != sizeof(*ph) ||
	    !eh->e_phnum || eh->e_phnum > 16)
		return -ENOEXEC;
	ph = kmalloc_array(eh->e_phnum, sizeof(*ph), GFP_KERNEL);
	if (!ph)
		return -ENOMEM;
	pos = eh->e_phoff;
	ret = kernel_read(bprm->file, ph, eh->e_phnum * sizeof(*ph), &pos);
	if (ret != eh->e_phnum * sizeof(*ph)) {
		ret = ret < 0 ? ret : -EIO;
		goto out;
	}
	ret = -ENOEXEC;
	for (i = 0; i < eh->e_phnum; i++) {
		if (ph[i].p_type == PT_INTERP)
			goto out;		/* static only */
		if (ph[i].p_type != PT_LOAD)
			continue;
		if (ph[i].p_filesz > ph[i].p_memsz)
			goto out;
		if (!ph[i].p_memsz)
			continue;
		if (ph[i].p_vaddr >= ATRANS_WINDOW && ph[i].p_vaddr < ATRANS_WEND &&
		    ph[i].p_memsz <= ATRANS_WEND - ph[i].p_vaddr) {
			lo = min_t(unsigned long, lo, ph[i].p_vaddr);
			hi = max_t(unsigned long, hi, ph[i].p_vaddr + ph[i].p_memsz);
		} else if (ph[i].p_vaddr >= ATRANS_TEXT && ph[i].p_vaddr < ATRANS_TEND &&
			   ph[i].p_memsz <= ATRANS_TEND - ph[i].p_vaddr) {
			/* v3 shared text: read-only, no bss */
			if ((ph[i].p_flags & PF_W) || ph[i].p_filesz != ph[i].p_memsz) {
				pr_warn_ratelimited("%s: writable or bss segment at %#x in the ATRANS text window\n",
						    bprm->filename, ph[i].p_vaddr);
				ret = -EINVAL;
				goto out;
			}
			tlo = min_t(unsigned long, tlo, ph[i].p_vaddr);
			thi = max_t(unsigned long, thi, ph[i].p_vaddr + ph[i].p_memsz);
		} else if (ph[i].p_vaddr >= RP2350_SRAM_UTEXT && ph[i].p_vaddr < RP2350_SRAM_UTEXT_END &&
			   ph[i].p_memsz <= RP2350_SRAM_UTEXT_END - ph[i].p_vaddr) {
			/* SRAM text: read-only, no bss, only with SRAM for it */
			if ((ph[i].p_flags & PF_W) || ph[i].p_filesz != ph[i].p_memsz) {
				pr_warn_ratelimited("%s: writable or bss segment at %#x in the SRAM text\n",
						    bprm->filename, ph[i].p_vaddr);
				ret = -EINVAL;
				goto out;
			}
			if (!rp2350_sram_utext_ok()) {
				pr_warn_ratelimited("%s: no SRAM for its SRAM text (the HDMI display has it?)\n",
						    bprm->filename);
				goto out;
			}
			hhi = max_t(unsigned long, hhi, ph[i].p_vaddr + ph[i].p_memsz);
			continue;
		} else {
			goto out;		/* not ours (FDPIC binaries link at 0) */
		}
		if (eh->e_phoff >= ph[i].p_offset &&
		    eh->e_phoff + eh->e_phnum * sizeof(*ph) <= ph[i].p_offset + ph[i].p_filesz)
			phdr_va = ph[i].p_vaddr + eh->e_phoff - ph[i].p_offset;
	}
	if ((!hi && !thi) || (hhi && !thi))
		goto out;		/* SRAM text only with a text window */
	if (!hi)			/* text only: default 64 KiB stack */
		lo = hi = ATRANS_WINDOW + 0x10000;
	if (lo < ATRANS_WINDOW + ATRANS_MINSTACK) {
		pr_warn_ratelimited("%s: ATRANS program linked at %#lx: the stack goes below the image, link at 0x11020000\n",
				    bprm->filename, lo);
		ret = -EINVAL;
		goto out;
	}
	size = min(PAGE_ALIGN(hi) - ATRANS_WINDOW + ATRANS_HEAP0, ATRANS_MAX);

	/* an offset program, run as one (ofs_mode; not with SRAM text, and
	 * only where every block has a kernel address: no high pool) */
	if (ofs_mode && thi && !hhi && !atrans_pool_high_size()) {
		ofs_tab = ofs_table(bprm, eh, &nsites, &nwins);
		if (IS_ERR(ofs_tab)) {
			ret = PTR_ERR(ofs_tab);
			ofs_tab = NULL;
			goto out;
		}
	}

	ret = -ENOMEM;
	a = kzalloc(sizeof(*a), GFP_KERNEL);
	if (!a)
		goto out;
	a->stack_top = lo;
	bprm->mm->context.atrans = a;		/* freed with bprm->mm on failure */
	prev = atrans_alloc_begin(false);
	if (thi) {
		t = text_get(bprm, ph, eh->e_phnum, tlo, thi, hhi, &ofs_tab, nsites, nwins);
		if (IS_ERR(t)) {
			atrans_alloc_end(prev);
			ret = PTR_ERR(t);
			goto out;
		}
		a->text = t;			/* put with bprm->mm on failure */
	}
	kva = block_alloc(size);
	atrans_alloc_end(prev);
	if (!kva)
		goto out;
	set_block(bprm->mm, kva, size);
	if (atrans_pool_has(kva))
		atrans_pool_own(kva, bprm->mm, NULL);

	ret = begin_new_exec(bprm);		/* switches to bprm->mm: window = block */
	if (ret)
		goto out;
	set_personality(PER_LINUX_32BIT);
	setup_new_exec(bprm);
	mm = current->mm;

	for (i = 0; i < eh->e_phnum; i++) {
		if (ph[i].p_type != PT_LOAD || ph[i].p_vaddr >= ATRANS_TEXT)
			continue;	/* the text is in place already */
		if (ph[i].p_filesz) {
			pos = ph[i].p_offset;
			ret = kernel_read(bprm->file, (void *)ph[i].p_vaddr, ph[i].p_filesz, &pos);
			if (ret != ph[i].p_filesz) {
				ret = ret < 0 ? ret : -EIO;
				goto out;
			}
		}
		memset((void *)(ph[i].p_vaddr + ph[i].p_filesz), 0, ph[i].p_memsz - ph[i].p_filesz);
		if (ph[i].p_flags & PF_X) {
			mm->start_code = ph[i].p_vaddr;
			mm->end_code = ph[i].p_vaddr + ph[i].p_filesz;
		} else {
			mm->start_data = ph[i].p_vaddr;
			mm->end_data = ph[i].p_vaddr + ph[i].p_filesz;
		}
	}
	if (thi) {
		mm->start_code = tlo;
		mm->end_code = thi;
	}
	if (thi && mm->context.atrans->text->ofs) {
		/* text addresses in the data (function pointer tables), through
		 * the window: the displacement of this text */
		struct atrans_text *ot = mm->context.atrans->text;
		u32 d = ot->kva - ATRANS_TEXT;

		for (i = 0; i < ot->ofs_nsites; i++) {
			u32 site = ot->ofs_tab[i];

			if (site >= lo && site + 4 <= hi && !(site & 3))
				*(u32 *)site += d;
		}
	}
	/* Text and data are in their blocks now: drop the clean page cache the
	 * reads left (as POSIX_FADV_DONTNEED would). Those pages would sit
	 * scattered in free memory, splitting the runs the next block needs. */
	invalidate_mapping_pages(bprm->file->f_mapping, 0, -1);
	mm->start_brk = mm->brk = PAGE_ALIGN(hi);
	set_end_brk(mm);
	set_binfmt(&atrans_format);

	mm->start_stack = lo;
	ret = transfer_args_to_stack(bprm, &mm->start_stack);
	if (!ret)
		ret = atrans_tables(bprm, mm, eh, ph, phdr_va);
	if (ret)
		goto out;
	rp2350_atrans_set_tls(0);		/* flush_thread cleared the thread pointer */
	st.execs++;
	finalize_exec(bprm);
	start_thread(current_pt_regs(), (eh->e_entry | 1), mm->start_stack);	/* Thumb */
	if (thi && mm->context.atrans->text->ofs)
		ofs_enter(mm);
	ret = 0;
out:
	kfree(ofs_tab);		/* (the text keeps the one it was loaded with) */
	kfree(ph);
	return ret;
}

static struct linux_binfmt atrans_format = {
	.module = THIS_MODULE,
	.load_binary = load_atrans_binary,
};

static int atrans_show(struct seq_file *m, void *v)
{
	struct task_struct *p;

	seq_printf(m, "window %#lx, up to %lu KiB per process, loaded %#lx\n", ATRANS_WINDOW,
		   ATRANS_MAX >> 10, loaded);
	seq_printf(m, "mpu %s\n", mpu_size ? "on (window only for user mode)" : "off");
	seq_printf(m, "execs %lu forks %lu exits %lu live %lu (%lu KiB) nomem %lu badsp %lu cache drops %lu\n",
		   st.execs, st.forks, st.exits, st.live, st.live_bytes >> 10, st.nomem, st.badsp,
		   st.drops);
	seq_printf(m, "runs refused to keep the kernel's reserve %lu, taken down to low %lu, swap waits given up %lu\n",
		   st.reserve, st.lowres, st.gaveup);
	seq_printf(m, "mmaps %lu munmaps %lu mremaps %lu grows %lu (in place %lu) shrinks %lu\n",
		   st.mmaps, st.munmaps, st.mremaps, st.grows + st.grows_inplace, st.grows_inplace,
		   st.shrinks);
	seq_printf(m, "switches %lu, avg %lu cycles, max %lu\n", st.switches,
		   st.switches ? st.switch_cycles / st.switches : 0, st.switch_max);
	seq_printf(m, "fork copies %lu, avg %lu cycles, max %lu, avg %lu bytes\n", st.forks,
		   st.forks ? st.fork_cycles / st.forks : 0, st.fork_max,
		   st.forks ? st.fork_bytes / st.forks : 0);
	seq_printf(m, "grow copies %lu, avg %lu cycles, max %lu, avg %lu bytes\n", st.grows,
		   st.grows ? st.grow_cycles / st.grows : 0, st.grow_max,
		   st.grows ? st.grow_bytes / st.grows : 0);
	seq_printf(m, "texts %lu (%lu KiB in), loads %lu, shared hits %lu, evicted %lu, read in again %lu\n",
		   st.texts, st.text_bytes >> 10, st.text_loads, st.text_hits, st.text_evicts,
		   st.text_reloads);
	seq_printf(m, "offset: mode %d, execs %lu, switches %lu, register fixes %lu (in windows %lu, decoded %lu, walks cut short %lu), moves %lu, copy flushes %lu\n",
		   ofs_mode, st.ofs_execs, st.ofs_switches, st.ofs_fixes, st.ofs_winfixes, st.ofs_decfixes, st.ofs_decfails,
		   st.ofs_moves, st.ofs_flushes);
	atrans_pool_show(m);
	mutex_lock(&text_lock);
	{
		struct atrans_text *t;

		list_for_each_entry(t, &texts, list)
			seq_printf(m, "  text inode %lu: block %08lx %5lu KiB, %d users, %d out%s\n",
				   t->inode->i_ino, t->kva ? t->kva - CONFIG_DRAM_BASE : 0,
				   t->size >> 10, t->users, t->out, t->ofs ? ", offset" : "");
	}
	mutex_unlock(&text_lock);
	seq_puts(m, "  pid comm             block     KiB   brk        stack_top  text KiB\n");
	rcu_read_lock();
	for_each_process(p) {
		struct mm_struct *mm = p->mm;

		if (mm && mm->context.atrans_kva)
			seq_printf(m, "%5d %-16s %08lx %5lu   %08lx   %08lx   %5lu%s\n", task_pid_nr(p),
				   p->comm, mm->context.atrans_kva - CONFIG_DRAM_BASE,
				   mm->context.atrans_size >> 10, mm->brk,
				   mm->context.atrans ? mm->context.atrans->stack_top : 0,
				   mm_tsize(mm) >> 10, mm_ofs(mm) ? " ofs" : "");
	}
	rcu_read_unlock();
	return 0;
}

static int __init rp2350_atrans_init(void)
{
	/* DWT cycle counter, for the statistics */
	writel_relaxed(readl_relaxed((void __iomem *)0xe000edfc) | BIT(24), (void __iomem *)0xe000edfc);
	writel_relaxed(readl_relaxed((void __iomem *)0xe0001000) | 1, (void __iomem *)0xe0001000);
	atrans_map(0, 0);	/* nothing in the window until an ATRANS process runs */
	writel_relaxed(0, QMI_ATRANS7);	/* nor in the text window (reset: 4 MiB of PSRAM) */
	if ((readl_relaxed((void __iomem *)0xe000ed90) >> 8 & 0xff) < 4)
		panic("rp2350-atrans: needs 4 MPU regions");
	writel_relaxed(0, M33_MPU_CTRL);
	writel_relaxed(MAIR_NORMAL_WT, M33_MPU_MAIR0);	/* AttrIndx 0 */
	/* region 1: the thread pointer word, read-only (region 0 is set per process) */
	writel_relaxed(1, M33_MPU_RNR);
	writel_relaxed(ATRANS_TP | RBAR_AP_RO_ANY, M33_MPU_RBAR);
	writel_relaxed(((ATRANS_TP + ATRANS_TPSIZE - 1) & ~0x1fUL) | RLAR_EN, M33_MPU_RLAR);
	thread_register_notifier(&atrans_thread_nb);
	insert_binfmt(&atrans_format);	/* ahead of ELF FDPIC */
	proc_create_single("atrans", 0444, NULL, atrans_show);
	atrans_pool_init();
	pr_info("rp2350-atrans: per-process window %#lx, blocks up to %lu KiB\n", ATRANS_WINDOW,
		ATRANS_MAX >> 10);
	return 0;
}
core_initcall(rp2350_atrans_init);
