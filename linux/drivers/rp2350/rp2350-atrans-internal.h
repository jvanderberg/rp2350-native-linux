/* SPDX-License-Identifier: GPL-2.0 */
/*
 * Internals of rp2350-atrans.c shared with rp2350-atrans-swap.c. Not an ABI:
 * interrupts off for the window/MPU/cache helpers, mmap lock where noted.
 */
#ifndef RP2350_ATRANS_INTERNAL_H
#define RP2350_ATRANS_INTERNAL_H

#include <linux/list.h>
#include <linux/mm.h>
#include <linux/mm_types.h>
#include <linux/thread_info.h>
#include <linux/time64.h>

/*
 * Uniprocessor and not preemptible: the pool moves blocks without stopping
 * anyone (no task can run in a block while it moves), and the swap-in hook
 * relies on a task leaving the CPU only through schedule() or cond_resched()
 * (kernel/sched/core.c, patched): full preemption would add
 * preempt_schedule_irq(), unhooked, inside syscalls that touch user memory.
 */
#if defined(CONFIG_PREEMPTION) || defined(CONFIG_SMP)
#error "rp2350-atrans needs a uniprocessor kernel without forced preemption"
#endif

#define ATRANS_WINDOW	0x11000000UL
#define ATRANS_MAX	(4 * 1024 * 1024UL)
#define ATRANS_WEND	(ATRANS_WINDOW + ATRANS_MAX)
#define ATRANS_PAGES	(ATRANS_MAX >> PAGE_SHIFT)
#define ATRANS_HEAP0	(16 * 1024UL)	/* heap room at exec */
#define ATRANS_SLACK	(16 * 1024UL)	/* extra room on growth and in a fork child */
#define ATRANS_SHRINK	(32 * 1024UL)	/* shrink only when this much (and 1/4) is free */
#define ATRANS_MINSTACK	(8 * 1024UL)	/* smallest stack region accepted */
#define ATRANS_TP	ATRANS_WINDOW	/* thread pointer, read-only for user mode */
#define ATRANS_TPSIZE	32		/* one MPU granule */

#define ATRANS_TEXT	0x11C00000UL	/* shared text window (ATRANS7) */
#define ATRANS_TMAX	(4 * 1024 * 1024UL)
#define ATRANS_TEND	(ATRANS_TEXT + ATRANS_TMAX)

#define QMI_ATRANS4	((void __iomem *)0x400d0044)
#define QMI_ATRANS7	((void __iomem *)0x400d0050)
#define XIP_CACHED	0x10000000UL	/* the cached alias the maintenance window mirrors */
#define XIP_MAINT	0x18000000UL
#define XIP_SETWAY_HI	0x03ffc000UL	/* docs/qmi-atrans.md: set/way clean rewrites the tag */
#define XIP_OP_INVAL_ADDR 2		/* maintenance op (address bits 2:0) */
#define XIP_CACHE	(16 * 1024)
#define XIP_LINE	8
#define PSRAM_NOTRANS	0x1d000000UL	/* uncached, untranslated alias */
#define PSRAM_SIZE_MAX	(16 * 1024 * 1024UL)	/* what the QMI addresses on CS1 */

#define DWT_CYCCNT	((void __iomem *)0xe0001004)

/*
 * A task inside swap code (rp2350-atrans-swap.c: the swap-in hook, swapoff,
 * reclaim): its own sleeps don't recurse into the hook, its process is never
 * a victim, and block_alloc() leaves the superblocks alone (the task may hold
 * any lock it slept with). ARM uses TIF bits 0-4 and 17-23.
 */
#define TIF_ATRANS_SWAP	12
/* A task allowing pool compaction to move its own block and text
 * (atrans_alloc_begin): its process is also never a swap victim. */
#define TIF_ATRANS_ALLOC	13
/* The caller of atrans_alloc_begin() already holds current->mm->mmap_lock for
 * write (atrans_grow, fork), so atrans_block_move() need not trylock it. */
#define TIF_ATRANS_LOCKED	14

/*
 * Allow pool compaction to move current's own block and text, and keep
 * swap-out off current's process (mm_idle). Pass locked=true only when the
 * caller already holds current->mm->mmap_lock for write (atrans_grow, fork);
 * otherwise atrans_block_move() trylocks current->mm->mmap_lock so callers
 * holding mmap_lock without opting in (win_read, glass DMA) stay pinned.
 */
static inline unsigned int atrans_alloc_begin(bool locked)
{
	unsigned int prev = (test_and_set_thread_flag(TIF_ATRANS_ALLOC) ? 1 : 0) |
			    (test_thread_flag(TIF_ATRANS_LOCKED) ? 2 : 0);

	if (locked)
		set_thread_flag(TIF_ATRANS_LOCKED);
	return prev;
}

static inline void atrans_alloc_end(unsigned int prev)
{
	if (!(prev & 2))
		clear_thread_flag(TIF_ATRANS_LOCKED);
	if (!(prev & 1))
		clear_thread_flag(TIF_ATRANS_ALLOC);
}

/*
 * Shared text (ATRANS v3): the read-only PT_LOADs a program links in the
 * text window, loaded once per file into one block that every process
 * running the file maps through ATRANS7. Keyed by inode (plus size and
 * mtime; exec denies writes to a running binary anyway), counted, freed
 * with its last user.
 */
struct atrans_text {
	struct list_head list;
	struct inode *inode;		/* held */
	loff_t isize;
	struct timespec64 mtime;
	unsigned long kva, size;	/* block: window offset 0 = ATRANS_TEXT; kva 0: evicted */
	unsigned long start, end;	/* lowest text p_vaddr, highest end */
	unsigned long hot_end;		/* end of its SRAM text (RP2350_SRAM_UTEXT up), 0: none */
	int users;			/* processes (mms), under text_lock */
	/*
	 * Eviction: when every user is swapped out (out == users), nothing
	 * can run the text, and its block goes back to the pool; the first
	 * user back reads it in again from file (text_load). Not a program
	 * with SRAM text.
	 */
	int out;			/* users swapped out, under text_lock */
	bool evicting;			/* being evicted: the pool mustn't move it */
	struct mutex load_mutex;	/* an eviction or a reload under way */
	struct file *file;		/* held, to read it in again */
	unsigned int nseg;		/* its segments: block offset, file offset, bytes */
	struct { unsigned long off, len; loff_t pos; } seg[8];
	/*
	 * An offset program's text (docs/offset-processes.md), relocated by
	 * kva - ATRANS_TEXT for offset processes: pinned (never moved or
	 * evicted), and run in place rather than through ATRANS7. Its table
	 * (offset-postlink.py): the sites that hold text addresses (the data
	 * ones are relocated at each exec), and the absolute windows.
	 */
	bool ofs;
	u32 *ofs_tab;			/* kmalloc'd: sites, then (start, end, mask) */
	unsigned int ofs_nsites, ofs_nwins;
};

/* a device range an ATRANS process mapped (rp2350-atrans-dev.c) */
#define ATRANS_NDEV	3
struct rp2350_atrans_dev {
	unsigned long start, end;	/* the device's addresses */
	struct file *file;		/* held; NULL: free slot */
	int users;			/* mmaps of this range */
};

/* per-process state beyond mm->context.atrans_kva/atrans_size */
struct rp2350_atrans_mm {
	unsigned long stack_top;			/* lowest data-window p_vaddr */
	struct atrans_text *text;			/* NULL: v2 single window */
	struct rp2350_atrans_swap *swap;		/* rp2350-atrans-swap.c */
	struct rp2350_atrans_keep *keep;		/* its copy in swap, kept */
	bool text_out;		/* counted in text->out (swapped out, rp2350-atrans.c) */
	u64 zkey;		/* compressed tier: when it last didn't fit (mm_idle's key) */
	unsigned long zneed;	/* ...the image it would need then, ULONG_MAX: won't shrink */
	unsigned long map[BITS_TO_LONGS(ATRANS_PAGES)];	/* mmapped pages */
	struct rp2350_atrans_dev dev[ATRANS_NDEV];	/* device mappings */
	bool ofs;		/* an offset process: r9 = block - ATRANS_WINDOW, no window */
};

/*
 * Offset processes (docs/offset-processes.md). Their pointers are window
 * addresses, as an ATRANS process's are, but they reach them as r9 + p,
 * with r9 = kva - ATRANS_WINDOW: the window is never mapped for them, the
 * kernel reaches their block through its kva (cached, so coherent with
 * them), and a switch to one flushes nothing. sp is absolute. A move
 * (compaction, growth, swap-in) rebases sp, r9 and the registers an
 * absolute window holds (ofs_fix_regs), lazily: a task's saved r9 says
 * which base its registers are relative to.
 */
#define SHT_OFFSET_REL	0x6F465301
#define OFS_MAGIC	0x3253464fU	/* "OFS2" */

static inline bool mm_ofs(struct mm_struct *mm)
{
	return mm && mm->context.atrans && mm->context.atrans->ofs;
}

/* a user sp as a window address (an offset process's is absolute) */
static inline unsigned long user_wsp(struct mm_struct *mm, struct pt_regs *regs)
{
	return mm_ofs(mm) ? regs->ARM_sp - regs->ARM_r9 : regs->ARM_sp;
}

/* rp2350-atrans-dev.c: device mappings (MPU regions 5-7) */
struct seq_file;
void rp2350_atrans_dev_mpu(struct mm_struct *mm);	/* interrupts off */
unsigned long rp2350_atrans_dev_mmap(struct file *file, unsigned long len, unsigned long prot,
				     unsigned long flags, unsigned long pgoff); /* -ENOSYS: not one */
bool rp2350_atrans_dev_munmap(struct mm_struct *mm, unsigned long start, size_t len);
void rp2350_atrans_dev_dup(struct rp2350_atrans_mm *a);
void rp2350_atrans_dev_exit(struct rp2350_atrans_mm *a);
void rp2350_atrans_dev_show(struct seq_file *m, struct mm_struct *mm);

struct rp2350_atrans_swap;
struct rp2350_atrans_keep;

extern unsigned long loaded;		/* kva of the block ATRANS4 maps, 0: none */

static inline void *notrans(unsigned long kva)	/* uncached, untranslated alias */
{
	return (void *)(PSRAM_NOTRANS + kva - CONFIG_DRAM_BASE);
}

/* A block in the kernel's RAM, which the kernel may address (bios, reads
 * into it); false: in the high pool, past the kernel's RAM, reached only
 * through notrans() and the windows (rp2350-atrans-pool.c). */
static inline bool block_direct(unsigned long kva)
{
	return kva < (unsigned long)high_memory;
}

/* shared text out of the pool while no user is resident (rp2350-atrans.c),
 * from swap: out after a swap-out (victim's mmap lock and swap_lock held),
 * in before a swap-in, which it may fail (-ENOMEM: try again; -EIO: the
 * program's file can't be read back) */
void rp2350_atrans_text_out(struct mm_struct *mm);
int rp2350_atrans_text_in(struct mm_struct *mm);
bool rp2350_atrans_text_needs_in(struct mm_struct *mm);

/* cache and windows (interrupts off) */
void xip_flush_all(void);			/* clean + invalidate everything */
void atrans_map(unsigned long kva, unsigned long size);	/* ATRANS4 (after a flush) */
void text_map(struct mm_struct *mm);		/* ATRANS7 (after a flush) */
void mpu_confine(struct mm_struct *mm);		/* MPU regions for mm, NULL: off */
void tp_store(unsigned long tp);		/* the thread pointer word */
void ofs_load(struct mm_struct *mm);		/* current, offset: MPU, tp, delta, registers */
extern unsigned long rp2350_ofs_delta;	/* current's kva - ATRANS_WINDOW, offset only */
/* mm (current) into the windows: flush, ATRANS4/7, MPU, thread pointer.
 * Takes care of interrupts itself; a no-op if its block is loaded. */
void ensure_loaded(struct mm_struct *mm);

/* blocks */
unsigned long block_alloc(unsigned long size);	/* may sleep; 0: ENOMEM */
void block_free(unsigned long kva, unsigned long size);
void block_trim(unsigned long kva, unsigned long size, unsigned long nsize);	/* keep the front */
void set_block(struct mm_struct *mm, unsigned long kva, unsigned long size);
void atrans_rss_set(struct mm_struct *mm, int member, unsigned long pages);	/* MM_* counter */
unsigned long used_top(struct mm_struct *mm);	/* brk or the highest mapped page */
void atrans_for_each_used(struct mm_struct *mm, unsigned long sp,
			  void (*fn)(unsigned long off, unsigned long len, void *arg), void *arg);

/* the ATRANS pool (rp2350-atrans-pool.c), under block_alloc()/block_free() */
unsigned long block_alloc_run(unsigned long size);	/* page allocator run, 0: none */
unsigned long atrans_run_take_at(unsigned long kva, unsigned long max);	/* bytes taken */
unsigned long atrans_pool_lend(unsigned long pages);	/* pages given to the page allocator */
unsigned long atrans_pool_free_bytes(void);		/* free space in the pool */
unsigned long atrans_pool_size(void);			/* bytes, both pools, 0: no pool */
unsigned long atrans_pool_high_size(void);		/* bytes in the high pool */
int atrans_pool_shake(bool high);	/* testing: move every process block */
bool atrans_may_move(struct mm_struct *mm, struct atrans_text *t);
bool atrans_block_move(struct mm_struct *mm, struct atrans_text *t, unsigned long src,
		       unsigned long dst, unsigned long size);	/* false: can't now */
bool atrans_pool_has(unsigned long kva);
unsigned long atrans_pool_alloc(unsigned long size);	/* 0: no room */
void atrans_pool_free(unsigned long kva);
bool atrans_pool_extend(unsigned long kva, unsigned long nsize);
void atrans_pool_trim(unsigned long kva, unsigned long nsize);
void atrans_pool_own(unsigned long kva, struct mm_struct *mm, struct atrans_text *t);
void atrans_pool_sync(void);	/* any move under way is done */
bool atrans_pool_lower(struct mm_struct *mm);	/* current's block into the kernel's RAM */
void atrans_pool_mark_free(u8 *cls, unsigned long start_pfn, unsigned long end_pfn);
#define ATRANS_PICK_MAX	32				/* candidates atrans_pool_pick takes */
unsigned long atrans_pool_pick(unsigned long pages, const unsigned long *kva,
			       const unsigned long *npages, unsigned int n, bool *pick);
void atrans_pool_show(struct seq_file *m);
void atrans_pool_diag(unsigned long *size, unsigned long *free, unsigned long *largest);
int rp2350_atrans_swap_diag(char *buf, int len);	/* the last swap_reclaim's reasons */
void atrans_pool_init(void);

/* implemented by rp2350-atrans-swap.c (weak defaults in rp2350-atrans.c) */
bool rp2350_atrans_swap_reclaim(unsigned long size);	/* true: retry, memory freed */
void rp2350_atrans_swap_exit(struct mm_struct *mm);	/* free a->swap */
bool rp2350_atrans_swap_out_idle(void);		/* true: one process swapped out */
int rp2350_atrans_swap_access(struct mm_struct *mm, unsigned long addr, void *buf,
			      int len, int write);	/* /proc access, swapped out */
bool rp2350_atrans_swap_zmove(struct mm_struct *mm, unsigned long src, unsigned long dst,
			      unsigned long size);	/* the pool moves a compressed image */
/* bring current's process back from swap (rp2350-atrans-swap.c); 0: resident */
enum { ATRANS_SWIN_USER, ATRANS_SWIN_UACCESS, ATRANS_SWIN_LOCKED };
int rp2350_atrans_swap_self(int how);

#endif
