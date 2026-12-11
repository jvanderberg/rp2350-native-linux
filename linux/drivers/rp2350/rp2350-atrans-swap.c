// SPDX-License-Identifier: GPL-2.0
/*
 * Whole-process swapping for ATRANS processes (rp2350-atrans.c), classic
 * Unix style. nommu Linux has no CONFIG_SWAP (it needs page tables), but an
 * ATRANS process lives in one PSRAM block whose window address never
 * changes, so the whole block can go to disk and come back anywhere.
 * See docs/atrans-swap.md.
 *
 * Swap out (when a block for exec, fork or growth can't be found, or free
 * memory is below the "low" threshold): pick an ATRANS process none of
 * whose tasks is current, inside swap code or inside a bio submission
 * (mm_idle: its swap-in couldn't issue I/O) (stopped ones first, then
 * blocked ones, then runnable ones not swapped in during the last second;
 * each by the time they last ran; a blocked one whose timer fires before
 * its swap-out and swap-in could be done only if nothing else will do:
 * wakes_get), take its mmap lock (trylock: a process
 * blocked while holding it is skipped; growth holds it throughout), write
 * what it uses (the same notion as fork: the stack from sp, image..brk,
 * the mapped runs) to swap slots, free the block, and set atrans_kva =
 * atrans_size = 0. A swapped-out process has no block, and
 * mm->context.atrans->swap says where its data is. Shared text stays.
 *
 * Swap cache: a process keeps its slots after it comes back (a->keep: per
 * page, the slot, an xxh64 of what it holds, and whether that is valid), so
 * the next swap-out writes only the pages whose hash changed. A page of
 * zeros is neither written nor read, only cleared at swap-in. Kept copies
 * of resident processes are dropped when slots run short.
 *
 * Compressed tier ("z KIB"): without a swap device, or with it full, a
 * process is LZ4-compressed into the front of its own block instead, which
 * is then cut down (z_out, below).
 *
 * Swap in, on first access: a user access in a syscall (access_ok and the
 * other user-access checks in rp2350-atrans.c), the process's own mmap
 * hooks, or its way back to user mode (TIF_NOTIFY_RESUME, set on each of
 * its tasks at swap-out: rp2350_atrans_swap_user), whichever comes first;
 * rp2350_atrans_swap_self allocates a block (swapping others out if
 * needed), reads the data back and loads the window, in the task's own
 * context, where it may sleep. Window addresses never change, so the
 * process doesn't notice. Not at the end of schedule(): a task wakes there
 * holding whatever it slept with (s_umount, a bio submission), and a
 * swap-in allocates, reclaims and does I/O.
 *
 * Races. Swap-out sets state OUT before its I/O and frees the block only
 * after it. If a task of the victim wakes meanwhile, the hook just marks the
 * swap-out CANCELled and goes on running in its intact block (it doesn't
 * wait: it may hold a lock the I/O needs); swap-out then throws its copy
 * away. A task in swap code carries TIF_ATRANS_SWAP: the hook leaves it
 * alone (no recursion from the sleeps inside swap code) and its process is
 * never picked as a victim. Nor is the process of a task allocating in its
 * own fork or growth (TIF_ATRANS_ALLOC): it copies from its window once the
 * allocation returns. Nor one in exec (in_execve).
 *
 * Locks: swap_lock (mutex) serialises all swapping and the slot map; it
 * may be taken with an mmap lock held (growth, /proc readers), so with it
 * held, mmap locks are only ever trylocked. swap_spin covers the state
 * changes the hook races with.
 *
 * Cache: the I/O goes through the block's kernel address (struct pages,
 * bios), which nothing else uses for a live block; a block in the high pool
 * has none, and its I/O goes through bounce pages and the uncached alias
 * (sw.bounce, taken at swapon if there is a high pool). Before writing a block
 * out, the window's lines are written back (sw_flush), but the window is
 * emptied only once the swap-out has succeeded; after any swap I/O the XIP
 * cache is cleaned and invalidated, so the block's kernel-address lines
 * never outlive the I/O.
 *
 * Window: switch_mm skips the switch back to a process whose mm a kernel
 * thread had borrowed (lazy active_mm), so anything that moved or unloaded
 * its block meanwhile (pool compaction from kswapd, a swap-out from the
 * background worker) would leave it an empty or stale window. The hook
 * reloads current's window whenever it doesn't show current's block.
 *
 * Swap space: a block device or a regular file (its blocks are looked up
 * once with bmap and then written directly, as swapon does) with a Linux
 * swap signature (mkswap): page 0 is the header, slots are pages 1 up to
 * last_page. `echo /dev/xxx > /proc/atrans-swap` starts it, `echo off`
 * swaps everything back in and stops it (EBUSY if that doesn't fit; "off
 * force", or the card gone, kills what doesn't, with a log line). A process
 * that can't come back (read error, or still no room after about 3 s) is
 * killed with a log line, never left waiting. A process's data goes into
 * one contiguous run of slots when there is one.
 */
#include <linux/bio.h>
#include <linux/blkdev.h>
#include <linux/delay.h>
#include <linux/fs.h>
#include <linux/file.h>
#include <linux/hrtimer.h>
#include <linux/init.h>
#include <linux/ktime.h>
#include <linux/lz4.h>
#include <linux/mm.h>
#include <linux/mutex.h>
#include <linux/proc_fs.h>
#include <linux/sched/clock.h>
#include <linux/sched/mm.h>
#include <linux/sched/signal.h>
#include <linux/sched/task_stack.h>
#include <linux/seq_file.h>
#include <linux/slab.h>
#include <linux/swap.h>
#include <linux/sysinfo.h>
#include <linux/uaccess.h>
#include <linux/unaligned.h>
#include <linux/vmalloc.h>
#include <linux/vmstat.h>
#include <linux/workqueue.h>
#include <linux/xxhash.h>
#include <asm/rp2350-atrans.h>
#include "rp2350-atrans-internal.h"

/*
 * a->swap states. OUT: being written out (the block still holds it).
 * CANCEL: a task of it woke meanwhile, the copy will be thrown away.
 * SWAPPED: in swap only. LOAD: back in a block, but swapped in by someone
 * else (swapoff): its window gets loaded when it next runs (the hook).
 * DEAD: its data is gone (an I/O error, or no room for it in time):
 * killed, it exits without memory.
 */
enum { SW_OUT = 1, SW_CANCEL, SW_SWAPPED, SW_LOAD, SW_DEAD };

#define SW_MAXEXT	24		/* more ranges than this are merged */

struct swext {
	u32 off;			/* first page, window offset in pages */
	u32 pages;
};

/*
 * A process's copy in swap, kept after it comes back: window page p is in
 * slot pg[p].slot, which holds data whose xxh64 is pg[p].hash if bit p of
 * ok is set. The next swap-out hashes every page it would write and writes
 * only those whose hash differs (in place, into the same slot), so a
 * process that changed little since it last came back costs little to send
 * out again; swap-in costs nothing extra (after a swap-out every page it
 * reads is ok). Dropped when the process exits, when swap runs short of
 * slots (resident processes' copies first: keep_drop), and at swapoff.
 * Under swap_lock. A bit cleared in ok (a write that failed or was
 * cancelled may have left the slot torn) means: write it next time.
 *
 * A page of zeros (bit set in zero; found by its hash, zero_hash, then
 * checked) is neither written nor read, only cleared at swap-in. It keeps
 * a slot all the same, so that slots stay in the order of the pages:
 * freeing them scattered the slots of pages that later stopped being zero,
 * and on the board that made the card's I/O a quarter slower per page,
 * more than not moving the zeros saved.
 */
#define SW_NOSLOT	U32_MAX

static u64 zero_hash;			/* xxh64 of a page of zeros */

struct swpg {
	u64 hash;
	u32 slot;
} __packed;

struct rp2350_atrans_keep {
	unsigned int npg;				/* pages [0, npg) */
	unsigned long ok[BITS_TO_LONGS(ATRANS_PAGES)];
	unsigned long zero[BITS_TO_LONGS(ATRANS_PAGES)];	/* page of zeros */
	struct swpg pg[];
};

struct rp2350_atrans_swap {
	int state;
	unsigned long size;		/* block size it had */
	unsigned long need;		/* window bytes in use: the end of the last range */
	unsigned long pages;		/* pages in swap */
	unsigned int n;
	unsigned long clip;		/* while collecting: the lowest offset kept */
	struct swext ext[SW_MAXEXT];
	pid_t pid;
	char comm[TASK_COMM_LEN];
	unsigned long when;		/* jiffies at swap-out */
	/* compressed in memory instead (zkva: its block, else 0): page j of
	 * the ranges at zat[j] in it, zlen[j] bytes (0: zeros, a page: as is) */
	unsigned long zkva, zsize;
	u32 *zat;
	u16 *zlen;
};

/* a swap file's blocks on the device: file pages [page, page + pages) */
struct swrun {
	unsigned long page, pages;
	sector_t sector;
};

static DEFINE_MUTEX(swap_lock);
static struct task_struct *swap_owner;	/* holder of swap_lock */
static DEFINE_SPINLOCK(swap_spin);

static struct {
	struct file *file;		/* what was named */
	struct file *bdev_file;		/* the block device, if one was named */
	struct block_device *bdev;	/* where the I/O goes */
	char name[64];
	unsigned long nslots;		/* slot i is page i + 1 of the device or file */
	unsigned long *map;
	unsigned long used, hint;
	struct swrun *runs;		/* a swap file: where its pages are */
	unsigned int nruns;
	void *bounce;			/* for blocks in the high pool, or NULL */
	unsigned long bounce_pages;
} sw;

#define SW_BOUNCE	16		/* pages: the bounce buffer's size, at most */

static bool draining;			/* swapoff: no new swap-outs */
static bool sw_verify;			/* DEBUG: check every page read back against its hash */

/*
 * The compressed tier: a process LZ4-compressed, a page at a time, into the
 * front of its own block, which is then cut down to what that took; it
 * comes back decompressed into a new block. No I/O, and no memory needed at
 * the moment memory is short: the image is made in place. Zero pages cost
 * nothing; pages LZ4 can't shrink are stored as they are. On with "z KIB"
 * in /proc/atrans-swap (the most its images may hold in all), and used when
 * there is no swap device or it is full (swap_out), for a process whose
 * image comes to 3/4 of it or less. Images are pool blocks owned by their
 * process: the pool moves them like any other (rp2350_atrans_swap_zmove).
 * Under swap_lock.
 */
static struct {
	unsigned long max, used;	/* bytes: budget, in images */
	void *wrk, *src, *dst;		/* z_compress's table; a page to compress from, one for its output */
	unsigned long outs, ins, out_pages, in_pages, zero, raw, toobig, full, guessed, skip, nomem, moves;
	u64 out_ns, in_ns, fail_ns;
} zs;

/* swapping is on: a swap device, or the compressed tier */
static bool swap_on(void)
{
	return READ_ONCE(sw.bdev) || READ_ONCE(zs.max);
}

/* the last rp2350_atrans_swap_reclaim(), for block_alloc's failure line:
 * what reclaim_for and reclaim_one did, and the processes passed over */
static struct {
	int rf, none, ro;		/* -1: not run */
	unsigned int cand, sk_cancel, sk_swapped, sk_busy, sk_exec, sk_new, sk_recent, sk_soon;
} dg;
static unsigned long low_kb;		/* background swap-out below this much free memory */
static unsigned int low_age = 5;	/* ...of processes asleep at least this long (s) */

static struct {
	unsigned long outs, out_pages, ins, in_pages;
	u64 out_ns, in_ns, out_max, in_max;
	unsigned long cancels, ioerr, nospace, nomem, remote, retries, background, targeted, lend;
	unsigned long killed, drained, reloads, lend_waits, lend_timeouts, odd, recancel;
	unsigned long out_kept, keep_drops;	/* pages not written (unchanged); copies dropped */
	unsigned long out_zero, in_zero;	/* pages of zeros: not written, not read */
	unsigned long soon;			/* victims passed over: their timer was due */
	u64 hash_ns;
} st;

/* ---- cache ---------------------------------------------------------------------- */

static void sw_flush(void)		/* clean + invalidate the XIP cache */
{
	unsigned long flags;

	local_irq_save(flags);
	xip_flush_all();
	local_irq_restore(flags);
}

/* if the block at kva is in the window, write its lines back and empty the
 * window: then the block can be read through its kernel address */
static void sw_unload(unsigned long kva)
{
	unsigned long flags;

	local_irq_save(flags);
	if (kva && loaded == kva) {
		xip_flush_all();
		atrans_map(0, 0);
	}
	local_irq_restore(flags);
}

/* ---- locking ------------------------------------------------------------------ */

/* Take swap_lock unless current holds it already; returns whether it did. */
static bool swap_get(void)
{
	if (swap_owner == current)
		return false;
	set_thread_flag(TIF_ATRANS_SWAP);
	mutex_lock(&swap_lock);
	swap_owner = current;
	return true;
}

static void swap_put(bool took)
{
	if (!took)
		return;
	swap_owner = NULL;
	mutex_unlock(&swap_lock);
	clear_thread_flag(TIF_ATRANS_SWAP);
}

/* ---- slots ---------------------------------------------------------------------- */

static long slots_get(unsigned long n)
{
	unsigned long s;

	s = bitmap_find_next_zero_area(sw.map, sw.nslots, sw.hint, n, 0);
	if (s >= sw.nslots)
		s = bitmap_find_next_zero_area(sw.map, sw.nslots, 0, n, 0);
	if (s >= sw.nslots)
		return -1;
	bitmap_set(sw.map, s, n);
	sw.used += n;
	sw.hint = s + n;
	return s;
}

static void slot_free(u32 slot)
{
	if (WARN_ON_ONCE(!sw.map))
		return;		/* (swapoff frees every kept copy first) */
	bitmap_clear(sw.map, slot, 1);
	sw.used--;
}

/* forget mm's kept copy: its slots go back */
static void keep_free(struct rp2350_atrans_mm *a)
{
	struct rp2350_atrans_keep *k = a->keep;
	unsigned int p;

	if (!k)
		return;
	for (p = 0; p < k->npg; p++)
		if (k->pg[p].slot != SW_NOSLOT)
			slot_free(k->pg[p].slot);
	a->keep = NULL;
	kvfree(k);
}

/* mm's kept copy, covering at least window pages [0, npg); may sleep */
static struct rp2350_atrans_keep *keep_get(struct rp2350_atrans_mm *a, unsigned int npg)
{
	struct rp2350_atrans_keep *k = a->keep, *n;
	unsigned int p, old = k ? k->npg : 0;

	if (k && npg <= old)
		return k;
	n = kvmalloc(struct_size(n, pg, npg), GFP_NOIO);
	if (!n)
		return NULL;
	bitmap_zero(n->ok, ATRANS_PAGES);
	bitmap_zero(n->zero, ATRANS_PAGES);
	if (k) {
		memcpy(n->pg, k->pg, old * sizeof(*k->pg));
		bitmap_copy(n->ok, k->ok, ATRANS_PAGES);
		bitmap_copy(n->zero, k->zero, ATRANS_PAGES);
	}
	for (p = old; p < npg; p++)
		n->pg[p].slot = SW_NOSLOT;
	n->npg = npg;
	kvfree(k);
	a->keep = n;
	return n;
}

/*
 * Slots are short: forget the kept copies of resident processes (not
 * `except`, the one being swapped out). They cost only rewrites later.
 * Under task_lock(p) with p->mm == mm, mm can't reach exit_mmap (p holds
 * it), so its atrans state stays put. Returns the slots freed.
 */
static unsigned long keep_drop(struct mm_struct *except)
{
	struct task_struct *p;
	unsigned long before = sw.used;

	rcu_read_lock();
	for_each_process(p) {
		struct mm_struct *mm;

		struct rp2350_atrans_swap *s;
		struct rp2350_atrans_mm *a;

		task_lock(p);
		mm = p->mm;
		a = mm && mm != except ? mm->context.atrans : NULL;
		s = a ? a->swap : NULL;
		/* resident (LOAD too: swapoff brought it back, its own hook
		 * hasn't run yet), or compressed in memory: not reading or
		 * writing its slots */
		if (a && a->keep &&
		    ((mm->context.atrans_kva && (!s || s->state == SW_LOAD)) ||
		     (s && s->zkva && s->state == SW_SWAPPED)))
			keep_free(a);
		task_unlock(p);
	}
	rcu_read_unlock();
	if (before != sw.used)
		st.keep_drops++;
	return before - sw.used;
}

/* ---- I/O -------------------------------------------------------------------------- */

/* device sector of slot `slot`, and how many pages from there are contiguous */
static sector_t slot_sector(unsigned long slot, unsigned long *run)
{
	unsigned long page = slot + 1;	/* page 0: the swap header */
	unsigned int lo = 0, hi = sw.nruns, mid;

	if (!sw.runs) {
		*run = ULONG_MAX;
		return (sector_t)page << (PAGE_SHIFT - SECTOR_SHIFT);
	}
	while (lo + 1 < hi) {		/* the last run starting at or before page */
		mid = (lo + hi) / 2;
		if (sw.runs[mid].page <= page)
			lo = mid;
		else
			hi = mid;
	}
	*run = sw.runs[lo].page + sw.runs[lo].pages - page;
	return sw.runs[lo].sector + ((sector_t)(page - sw.runs[lo].page) << (PAGE_SHIFT - SECTOR_SHIFT));
}

struct swio {
	atomic_t pending;
	struct completion done;
	blk_status_t err;
};

static void swio_end(struct bio *bio)
{
	struct swio *io = bio->bi_private;

	if (bio->bi_status)
		io->err = bio->bi_status;
	bio_put(bio);
	if (atomic_dec_and_test(&io->pending))
		complete(&io->done);
}

static void swio_init(struct swio *io)
{
	io->err = BLK_STS_OK;
	atomic_set(&io->pending, 1);
	init_completion(&io->done);
}

static int swio_wait(struct swio *io)
{
	if (!atomic_dec_and_test(&io->pending))
		wait_for_completion_io(&io->done);
	return io->err ? -EIO : 0;
}

/*
 * Submit the I/O for `pages` pages to or from slots slot.. on, as bios of
 * up to 1 MiB: page i at kv[i], or (kv NULL) at kva + i pages, kernel
 * addresses. The pages needn't be next to each other: one command for the
 * card covers a run of slots, whatever pages hold them.
 */
static void swio_submit(struct swio *io, blk_opf_t op, const unsigned long *kv, unsigned long kva,
			unsigned long slot, unsigned long pages)
{
	unsigned long i = 0;

	while (i < pages) {
		unsigned long run, n, j;
		sector_t sec = slot_sector(slot + i, &run);
		struct bio *bio;

		n = min3(pages - i, run, (unsigned long)BIO_MAX_VECS);
		bio = bio_alloc(sw.bdev, n, op, GFP_NOIO);
		bio->bi_iter.bi_sector = sec;
		bio->bi_end_io = swio_end;
		bio->bi_private = io;
		for (j = i; j < i + n; j++)
			__bio_add_page(bio, virt_to_page((void *)(kv ? kv[j] : kva + (j << PAGE_SHIFT))),
				       PAGE_SIZE, 0);
		atomic_inc(&io->pending);
		submit_bio(bio);
		i += n;
	}
}

/* Read or write `pages` pages at kernel address kva from or to slot `slot`
 * on: all of it in flight at once. */
static int swap_rw_direct(blk_opf_t op, unsigned long kva, unsigned long slot, unsigned long pages)
{
	struct swio io;
	struct blk_plug plug;

	swio_init(&io);
	blk_start_plug(&plug);
	swio_submit(&io, op, NULL, kva, slot, pages);
	blk_finish_plug(&plug);
	return swio_wait(&io);
}

/* swap_rw_direct() for a block with no kernel address (the high pool):
 * through the bounce buffer, a piece at a time, and the uncached alias */
static int swap_rw(blk_opf_t op, unsigned long kva, unsigned long slot, unsigned long pages)
{
	unsigned long n;
	int err = 0;

	if (block_direct(kva))
		return swap_rw_direct(op, kva, slot, pages);
	if (!sw.bounce)
		return -ENOMEM;
	while (pages && !err) {
		n = min(pages, sw.bounce_pages);
		if (op_is_write(op))
			memcpy(sw.bounce, notrans(kva), n << PAGE_SHIFT);
		err = swap_rw_direct(op, (unsigned long)sw.bounce, slot, n);
		if (!err && !op_is_write(op))
			memcpy(notrans(kva), sw.bounce, n << PAGE_SHIFT);
		kva += n << PAGE_SHIFT;
		slot += n;
		pages -= n;
	}
	return err;
}

/* the pages of one run of slots (keep_rw), under swap_lock */
static unsigned long sw_vec[BIO_MAX_VECS];

/* a run for a block in the high pool: through the bounce buffer */
static int swap_rw_bounce(blk_opf_t op, const unsigned long *kv, unsigned long slot,
			  unsigned long pages)
{
	unsigned long n, i;
	int err = 0;

	if (!sw.bounce)
		return -ENOMEM;
	while (pages && !err) {
		n = min(pages, sw.bounce_pages);
		if (op_is_write(op))
			for (i = 0; i < n; i++)
				memcpy(sw.bounce + (i << PAGE_SHIFT), notrans(kv[i]), PAGE_SIZE);
		err = swap_rw_direct(op, (unsigned long)sw.bounce, slot, n);
		if (!err && !op_is_write(op))
			for (i = 0; i < n; i++)
				memcpy(notrans(kv[i]), sw.bounce + (i << PAGE_SHIFT), PAGE_SIZE);
		kv += n;
		slot += n;
		pages -= n;
	}
	return err;
}

/* one run of keep_rw: slots slot.. on, pages at sw_vec[] */
static int keep_run(blk_opf_t op, bool direct, unsigned long slot, unsigned long n)
{
	struct swio io;

	if (!direct)
		return swap_rw_bounce(op, sw_vec, slot, n);
	swio_init(&io);
	swio_submit(&io, op, sw_vec, 0, slot, n);
	return swio_wait(&io);
}

/*
 * Read or write the pages of s's ranges through their kept slots; only the
 * pages in `dirty` (NULL: all of them). Pages of zeros are skipped: on a
 * read they are cleared. A run of consecutive slots is one command for the
 * card even when its pages aren't next to each other. Runs go one at a
 * time: measured on the board, queueing them all at once was no faster
 * (single pages: 1.4 ms each against 1.3).
 */
static int keep_rw(struct rp2350_atrans_swap *s, struct rp2350_atrans_keep *k, blk_opf_t op,
		   unsigned long kva, const unsigned long *dirty)
{
	bool direct = block_direct(kva);
	unsigned long n = 0, slot0 = 0;
	unsigned int i;
	int err = 0;
	u32 p, end;

	for (i = 0; i < s->n && !err; i++)
		for (p = s->ext[i].off, end = p + s->ext[i].pages; p < end && !err; p++) {
			unsigned long pa = kva + ((unsigned long)p << PAGE_SHIFT);

			if (dirty && !test_bit(p, dirty))
				continue;
			if (test_bit(p, k->zero)) {	/* (never dirty) */
				if (!op_is_write(op)) {
					memset(direct ? (void *)pa : notrans(pa), 0, PAGE_SIZE);
					st.in_zero++;
				}
				continue;
			}
			if (n && (k->pg[p].slot != slot0 + n || n == ARRAY_SIZE(sw_vec))) {
				err = keep_run(op, direct, slot0, n);
				n = 0;
				if (err)
					break;
			}
			if (!n)
				slot0 = k->pg[p].slot;
			sw_vec[n++] = pa;
		}
	if (n && !err)
		err = keep_run(op, direct, slot0, n);
	return err;
}

/* a page of a block: through its kernel address, or the uncached alias */
static u64 page_hash(unsigned long kva)
{
	return xxh64(block_direct(kva) ? (void *)kva : notrans(kva), PAGE_SIZE, 0);
}

static bool page_zero(unsigned long kva)
{
	return !memchr_inv(block_direct(kva) ? (void *)kva : notrans(kva), 0, PAGE_SIZE);
}

/* ---- compressed in memory ----------------------------------------------------------- */

/* a block's bytes, through its kernel address or the uncached alias */
static void blk_read(void *buf, unsigned long a, size_t n)
{
	memcpy(buf, block_direct(a) ? (void *)a : notrans(a), n);
}

static void blk_write(unsigned long a, const void *buf, size_t n)
{
	memcpy(block_direct(a) ? (void *)a : notrans(a), buf, n);
}

/* the window page of s's j-th page (ranges in order) */
static unsigned int z_page(struct rp2350_atrans_swap *s, unsigned int j)
{
	unsigned int i;

	for (i = 0; i < s->n; i++) {
		if (j < s->ext[i].pages)
			return s->ext[i].off + j;
		j -= s->ext[i].pages;
	}
	return 0;
}

/*
 * LZ4 (block format: LZ4_decompress_safe reads it) for one page, with a
 * 2 KiB table of 16-bit offsets. The kernel's LZ4_compress_default clears
 * its 16 KiB state on every call, and that alone fills the 16 KiB XIP
 * cache once per page: 2.5 MB/s on the board. Greedy, no frills; the step
 * grows over incompressible stretches, as LZ4's does. Returns the size, or
 * 0 if it doesn't fit in cap.
 */
#define ZH_BITS		10
#define Z_MINMATCH	4
#define Z_MFLIMIT	12		/* a match starts at least this far from the end */
#define Z_LASTLIT	5		/* and ends at least this far from it */

static u8 *z_lit(u8 *op, unsigned int len)	/* the extra length bytes */
{
	for (len -= 15; len >= 255; len -= 255)
		*op++ = 255;
	*op++ = len;
	return op;
}

static int z_compress(const u8 *src, u8 *dst, int cap, u16 *tab)
{
	const u8 *ip = src + 1, *anchor = src, *end = src + PAGE_SIZE;
	const u8 *mflimit = end - Z_MFLIMIT, *mlimit = end - Z_LASTLIT;
	u8 *op = dst, *oend = dst + cap, *token;
	unsigned int lit, ml, miss = 0;

	memset(tab, 0, sizeof(*tab) << ZH_BITS);
	while (ip < mflimit) {
		u32 seq = get_unaligned_le32(ip), h = (seq * 2654435761U) >> (32 - ZH_BITS);
		const u8 *ref = src + tab[h], *m, *r;

		tab[h] = ip - src;
		if (ref >= ip || get_unaligned_le32(ref) != seq) {
			ip += 1 + (miss++ >> 5);
			continue;
		}
		miss = 0;
		while (ip > anchor && ref > src && ip[-1] == ref[-1]) {
			ip--;
			ref--;
		}
		for (m = ip + Z_MINMATCH, r = ref + Z_MINMATCH; m < mlimit && *m == *r; m++, r++)
			;
		lit = ip - anchor;
		ml = m - ip - Z_MINMATCH;
		if (op + 1 + lit + lit / 255 + 1 + 2 + ml / 255 + 1 > oend)
			return 0;
		token = op++;
		*token = min(lit, 15U) << 4 | min(ml, 15U);
		if (lit >= 15)
			op = z_lit(op, lit);
		memcpy(op, anchor, lit);
		op += lit;
		put_unaligned_le16(ip - ref, op);
		op += 2;
		if (ml >= 15)
			op = z_lit(op, ml);
		ip = anchor = m;
	}
	lit = end - anchor;
	if (op + 1 + lit + lit / 255 + 1 > oend)
		return 0;
	token = op++;
	*token = min(lit, 15U) << 4;
	if (lit >= 15)
		op = z_lit(op, lit);
	memcpy(op, anchor, lit);
	return op + lit - dst;
}

/* page j of s's image (at img) into dst, a page with a kernel address */
static int z_get_to(struct rp2350_atrans_swap *s, unsigned long img, unsigned int j, void *dst)
{
	unsigned int n = s->zlen[j];
	const void *src;

	if (!n) {
		memset(dst, 0, PAGE_SIZE);
		return 0;
	}
	if (block_direct(img)) {
		src = (void *)(img + s->zat[j]);
	} else {
		blk_read(zs.dst, img + s->zat[j], n);
		src = zs.dst;
	}
	if (n == PAGE_SIZE) {
		memcpy(dst, src, PAGE_SIZE);
		return 0;
	}
	return LZ4_decompress_safe(src, dst, n, PAGE_SIZE) == PAGE_SIZE ? 0 : -EIO;
}

/* page j of s's image into zs.src */
static int z_get(struct rp2350_atrans_swap *s, unsigned long img, unsigned int j)
{
	return z_get_to(s, img, j, zs.src);
}

static void z_arrays_free(struct rp2350_atrans_swap *s)
{
	kfree(s->zat);
	kfree(s->zlen);
	s->zat = NULL;
	s->zlen = NULL;
}

/*
 * Undo z_out's first j pages: back where they were, from the last one down.
 * Page j's place starts at or above everything compressed before it, so
 * going downwards nothing still needed is overwritten (and z_get copies the
 * page's own bytes out first).
 */
static int z_restore(struct rp2350_atrans_swap *s, unsigned long kva, unsigned int j)
{
	int err = 0;

	while (j--) {
		if (z_get(s, kva, j))
			err = -EIO;
		blk_write(kva + ((unsigned long)z_page(s, j) << PAGE_SHIFT), zs.src, PAGE_SIZE);
	}
	return err;
}

/* page p of the block at kva compressed into zs.dst: its size, 0 for a
 * zero page, PAGE_SIZE if it doesn't shrink. *srcp: where it was read. */
static int z_one(unsigned long kva, unsigned int p, const u8 **srcp)
{
	unsigned long pa = kva + ((unsigned long)p << PAGE_SHIFT);
	const u8 *src = (void *)pa;
	int n;

	if (!block_direct(pa)) {	/* (uncached: copy it once) */
		memcpy(zs.src, notrans(pa), PAGE_SIZE);
		src = zs.src;
	}
	*srcp = src;
	if (!memchr_inv(src, 0, PAGE_SIZE))
		return 0;
	n = z_compress(src, zs.dst, PAGE_SIZE - 64, zs.wrk);
	return n > 0 ? n : PAGE_SIZE;
}

#define Z_SAMPLES	8

/*
 * The image s would need, from Z_SAMPLES pages spread over it. A failure
 * found only part way (over the budget) costs as much as a success, and
 * then the same again to put the pages back: on the board, with the budget
 * full, that was more CPU time than the successes took.
 */
static unsigned long z_estimate(struct rp2350_atrans_swap *s, unsigned long kva)
{
	unsigned int i, ns = min_t(unsigned long, s->pages, Z_SAMPLES);
	unsigned long sum = 0;
	const u8 *src;

	for (i = 0; i < ns; i++)
		sum += ALIGN(z_one(kva, z_page(s, i * s->pages / ns), &src), 4);
	return ns ? sum * s->pages / ns : 0;	/* (at most 32 KiB x 1024 pages) */
}

/*
 * Compress mm's pages (s's ranges) into the front of its own block at kva,
 * a page at a time: page j's result lands no higher than page j itself was
 * (every result is at most a page, and page j is copied out first), so
 * nothing not yet read is overwritten. Doesn't sleep. 0 (s->zsize: the
 * bytes used), or an error with the block as it was: -E2BIG, s->zsize the
 * image it would have needed (ULONG_MAX: it doesn't shrink enough).
 */
static int z_out(struct rp2350_atrans_swap *s, unsigned long kva)
{
	unsigned long c = 0, room = zs.max > zs.used ? zs.max - zs.used : 0, est;
	unsigned int i, j = 0, p, end;
	int n, err;

	if (!zs.wrk || room < PAGE_SIZE)
		return -ENOSPC;
	est = z_estimate(s, kva);
	if (est > room) {
		zs.full++;
		zs.guessed++;
		s->zsize = est;
		return -E2BIG;
	}
	s->zat = kmalloc_array(s->pages, sizeof(*s->zat), GFP_NOWAIT | __GFP_NOWARN);
	s->zlen = kmalloc_array(s->pages, sizeof(*s->zlen), GFP_NOWAIT | __GFP_NOWARN);
	if (!s->zat || !s->zlen) {
		zs.nomem++;
		z_arrays_free(s);
		return -ENOMEM;
	}
	for (i = 0; i < s->n; i++)
		for (p = s->ext[i].off, end = p + s->ext[i].pages; p < end; p++, j++) {
			unsigned long pa = kva + ((unsigned long)p << PAGE_SHIFT);
			const u8 *src;

			n = z_one(kva, p, &src);
			/* within the budget, and (past the first few pages) at
			 * most 3/4 of what it has read so far */
			if (c + n > room ||
			    (j >= 16 && c + n > (unsigned long)(j + 1) * (PAGE_SIZE / 4 * 3))) {
				if (c + n > room) {	/* at this rate, all of it */
					zs.full++;
					s->zsize = div_u64((u64)(c + n) * s->pages, j + 1);
				} else {
					zs.toobig++;
					s->zsize = ULONG_MAX;
				}
				err = z_restore(s, kva, j);
				z_arrays_free(s);
				return err ?: -E2BIG;
			}
			/* (a page stored as is may land on itself: memmove) */
			if (n == PAGE_SIZE && block_direct(pa))
				memmove((void *)(kva + c), src, PAGE_SIZE);
			else
				blk_write(kva + c, n == PAGE_SIZE ? src : zs.dst, n);
			s->zat[j] = c;
			s->zlen[j] = n;
			c += ALIGN(n, 4);
		}
	if (c > (unsigned long)s->pages * (PAGE_SIZE / 4 * 3)) {	/* (16 pages or fewer) */
		zs.toobig++;
		s->zsize = ULONG_MAX;
		err = z_restore(s, kva, j);
		z_arrays_free(s);
		return err ?: -E2BIG;
	}
	for (j = 0; j < s->pages; j++) {
		if (!s->zlen[j])
			zs.zero++;
		else if (s->zlen[j] == PAGE_SIZE)
			zs.raw++;
	}
	s->zsize = max(PAGE_ALIGN(c), PAGE_SIZE);
	return 0;
}

/* s's image, decompressed into the block at kva; doesn't sleep */
static int z_in(struct rp2350_atrans_swap *s, unsigned long kva)
{
	unsigned int j;

	for (j = 0; j < s->pages; j++) {
		unsigned long pa = kva + ((unsigned long)z_page(s, j) << PAGE_SHIFT);

		if (block_direct(pa)) {
			if (z_get_to(s, s->zkva, j, (void *)pa))
				return -EIO;
			continue;
		}
		if (z_get(s, s->zkva, j))
			return -EIO;
		blk_write(pa, zs.src, PAGE_SIZE);
	}
	return 0;
}

/* free s's image (swap_lock held) */
static void z_free(struct rp2350_atrans_swap *s)
{
	if (!s->zkva)
		return;
	block_free(s->zkva, s->zsize);
	zs.used -= s->zsize;
	s->zkva = 0;
	z_arrays_free(s);
}

/*
 * The pool moves the compressed image of mm (swapped out) from src to dst
 * (rp2350-atrans.c: atrans_block_move, pool_mutex held, so swap_lock only
 * trylocked; inside swap code, current holds it, and reads zkva again
 * after any allocation). Nothing reads an image while sleeping.
 */
bool rp2350_atrans_swap_zmove(struct mm_struct *mm, unsigned long src, unsigned long dst,
			      unsigned long size)
{
	struct rp2350_atrans_swap *s;
	bool took = false, ok = false;

	if (swap_owner != current) {
		if (!mutex_trylock(&swap_lock))
			return false;
		swap_owner = current;
		took = true;
	}
	s = mm->context.atrans ? mm->context.atrans->swap : NULL;
	if (s && s->state == SW_SWAPPED && s->zkva == src && s->zsize == size) {
		sw_flush();		/* lines under src's kernel address */
		memmove(notrans(dst), notrans(src), size);
		dsb(sy);
		s->zkva = dst;
		zs.moves++;
		ok = true;
	}
	if (took) {
		swap_owner = NULL;
		mutex_unlock(&swap_lock);
	}
	return ok;
}

static int z_set(unsigned long kib)
{
	if (kib && !zs.wrk) {
		zs.wrk = kmalloc(sizeof(u16) << ZH_BITS, GFP_KERNEL);
		zs.src = kmalloc(PAGE_SIZE, GFP_KERNEL);
		zs.dst = kmalloc(PAGE_SIZE, GFP_KERNEL);
		if (!zs.wrk || !zs.src || !zs.dst) {
			kfree(zs.wrk);
			kfree(zs.src);
			kfree(zs.dst);
			zs.wrk = zs.src = zs.dst = NULL;
			return -ENOMEM;
		}
	}
	WRITE_ONCE(zs.max, kib << 10);	/* (images already made stay) */
	return 0;
}

/* ---- swap out --------------------------------------------------------------------- */

static void add_ext(unsigned long off, unsigned long len, void *arg)
{
	struct rp2350_atrans_swap *s = arg;
	unsigned long first = off >> PAGE_SHIFT, end = PAGE_ALIGN(off + len) >> PAGE_SHIFT;
	struct swext *e = s->n ? &s->ext[s->n - 1] : NULL;

	/* the first range (stack, image, heap) is clipped at the stack page
	 * holding sp: atrans_for_each_used() can't tell that only one task
	 * uses mm (swap-out holds a reference), so it gives all of the stack */
	if (!s->n && off < s->clip) {
		len = off + len > s->clip ? off + len - s->clip : 0;
		off = s->clip;
		first = off >> PAGE_SHIFT;
	}
	if (!len)
		return;
	/* ranges come in ascending order; overlapping or adjacent ones join,
	 * and with no room left the last one stretches over the gap */
	if (e && (first <= e->off + e->pages || s->n == SW_MAXEXT)) {
		if (end > e->off + e->pages)
			e->pages = end - e->off;
		return;
	}
	s->ext[s->n].off = first;
	s->ext[s->n].pages = end - first;
	s->n++;
}

/* processes swapped in lately: not swapped out again while runnable for
 * SW_RESIDENT jiffies, or runnable processes would just take turns */
#define SW_RESIDENT	HZ
static struct { struct mm_struct *mm; unsigned long t; } recent[8];
static unsigned int recent_i;

static bool recently_in(struct mm_struct *mm)
{
	unsigned int i;

	for (i = 0; i < ARRAY_SIZE(recent); i++)
		if (recent[i].mm == mm && time_before(jiffies, recent[i].t + SW_RESIDENT))
			return true;
	return false;
}

/*
 * Processes whose swap-out was just cancelled (a task of theirs woke in the
 * middle of the write): not tried again for SW_RECANCEL by the shrinker
 * and the background worker (reclaim_one). The process is awake, so
 * writing it out again would be cancelled again, and the two would keep
 * writing it out for nothing. reclaim_for, for a process waiting for a
 * block, still counts them: without them it can find no way to the room
 * ("none") when one of them stands in the way, and the waiting exec, fork
 * or growth fails. Its retries are bounded (block_alloc's BLOCK_WAIT).
 * swap_lock held.
 */
#define SW_RECANCEL	(2 * HZ)
static struct { struct mm_struct *mm; unsigned long t; } recancel_mm[8];
static unsigned int recancel_i;

static bool just_cancelled(struct mm_struct *mm)
{
	unsigned int i;

	for (i = 0; i < ARRAY_SIZE(recancel_mm); i++)
		if (recancel_mm[i].mm == mm && time_before(jiffies, recancel_mm[i].t + SW_RECANCEL)) {
			st.recancel++;
			dg.sk_cancel++;
			return true;
		}
	return false;
}

/* sort key classes: the lowest goes first */
enum { K_STOPPED, K_BLOCKED, K_SOON, K_RUNNABLE };

/*
 * Tasks asleep on a timer (nanosleep, poll/select/epoll with a timeout,
 * timed futex waits: an hrtimer_sleeper), and when it fires. A process
 * whose timer fires before its swap-out and swap-in could be done is a bad
 * victim: in the soak a third of the swap-outs were cancelled because the
 * victim woke during the write, which wasted the card's time. The timers
 * are found in the hrtimer queues by their function, hrtimer_wakeup, whose
 * address a sleeper initialised here gives (it is static in hrtimer.c).
 * Filled at the start of each reclaim pass; under swap_lock.
 */
#define SW_WAKES	48
static struct {
	unsigned int n;
	struct { struct task_struct *t; s64 ns; } w[SW_WAKES];
} wakes;

static void wakes_get(void)
{
	struct hrtimer_sleeper probe;
	struct hrtimer_cpu_base *cb;
	enum hrtimer_restart (*fn)(struct hrtimer *);
	unsigned long flags;
	unsigned int b;

	wakes.n = 0;
	hrtimer_init_sleeper_on_stack(&probe, CLOCK_MONOTONIC, HRTIMER_MODE_REL);
	fn = probe.timer.function;
	cb = probe.timer.base->cpu_base;
	destroy_hrtimer_on_stack(&probe.timer);
	raw_spin_lock_irqsave(&cb->lock, flags);
	for (b = 0; b < HRTIMER_MAX_CLOCK_BASES; b++) {
		struct hrtimer_clock_base *base = &cb->clock_base[b];
		struct timerqueue_node *node;
		ktime_t now;

		if (!(cb->active_bases & BIT(b)))
			continue;
		now = base->get_time();
		for (node = timerqueue_getnext(&base->active); node && wakes.n < SW_WAKES;
		     node = timerqueue_iterate_next(node)) {
			struct hrtimer *t = container_of(node, struct hrtimer, node);
			struct hrtimer_sleeper *sl;

			if (t->function != fn)
				continue;
			sl = container_of(t, struct hrtimer_sleeper, timer);
			if (!sl->task)
				continue;
			wakes.w[wakes.n].t = sl->task;
			wakes.w[wakes.n].ns = ktime_to_ns(ktime_sub(hrtimer_get_expires(t), now));
			wakes.n++;
		}
	}
	raw_spin_unlock_irqrestore(&cb->lock, flags);
}

/* t's timer fires within the time mm's swap-out and swap-in would take:
 * about 0.8 ms per KiB of its block on the card (2 MB/s out, 3 MB/s in),
 * at least 50 ms */
static bool wakes_soon(struct task_struct *t, struct mm_struct *mm)
{
	s64 within = max_t(s64, 50 * NSEC_PER_MSEC,
			   (s64)(mm->context.atrans_size >> 10) * 800 * NSEC_PER_USEC);
	unsigned int i;

	for (i = 0; i < wakes.n; i++)
		if (wakes.w[i].t == t)
			return wakes.w[i].ns < within;
	return false;
}
#define K_SHIFT	62

/*
 * Whether mm can be swapped out: no task of it is current or in swap code,
 * and each one is off the CPU in a way that resumes through a swap-in hook:
 * blocked or preempted (both return through schedule() or, for
 * cond_resched, preempt_schedule_common(); with PREEMPT_NONE there is no
 * other way off the CPU). A task that has never run would start in
 * ret_from_fork instead, so it rules mm out, and so does one in exec. Also
 * reports the tasks'
 * number, the user sp of one, and a sort key: stopped first, then blocked,
 * then runnable (not swapped in during the last second), each by the time
 * they last ran. With `soon` (a reclaim pass, wakes filled), blocked tasks
 * whose timer is about to fire come after the other blocked ones (K_SOON).
 * rcu_read_lock held.
 */
static bool mm_idle(struct mm_struct *mm, unsigned int *ntasks, unsigned long *sp, u64 *key,
		    struct task_struct **who, bool soon)
{
	struct task_struct *g, *t;
	int class = K_STOPPED;
	u64 last = 0;

	*ntasks = 0;
	*sp = 0;
	for_each_process_thread(g, t) {
		if (t->mm != mm)
			continue;
		/* (A task preempted inside a bio submission is fine: it
		 * swaps in only when it touches user memory or returns to
		 * user mode, never from inside the submission.) */
		if (t == current || test_ti_thread_flag(task_thread_info(t), TIF_ATRANS_SWAP) ||
		    test_ti_thread_flag(task_thread_info(t), TIF_ATRANS_ALLOC)) {
			dg.sk_busy++;
			return false;
		}
		/* exec past exec_mmap: the new mm has its block but no brk yet
		 * (its "used" range wrapped round: 4 GB, "no space"), and the
		 * loader is still filling it through the window */
		if (t->in_execve) {
			dg.sk_exec++;
			return false;
		}
		if (task_is_running(t)) {
			if (!t->se.sum_exec_runtime) {
				dg.sk_new++;
				return false;		/* not started yet */
			}
			class = K_RUNNABLE;
		} else if (!task_is_stopped_or_traced(t)) {
			class = max(class, soon && wakes_soon(t, mm) ? K_SOON : K_BLOCKED);
		}
		last = max(last, t->se.exec_start);
		{
			unsigned long tsp = user_wsp(mm, task_pt_regs(t));

			if (tsp > ATRANS_WINDOW && tsp <= ATRANS_WINDOW + mm->context.atrans_size &&
			    tsp > *sp)
				*sp = tsp;
		}
		*who = t;
		(*ntasks)++;
	}
	if (class == K_RUNNABLE && recently_in(mm)) {
		dg.sk_recent++;
		return false;
	}
	if (class == K_SOON)
		dg.sk_soon++;
	*key = (u64)class << K_SHIFT | (last >> 2);
	return *ntasks != 0;
}

/* The best victim (mmget held), or NULL. `skip`: mms already tried. */
static struct mm_struct *pick_victim(struct mm_struct **skip, int nskip, unsigned long min_idle_ns,
				     bool direct)
{
	struct task_struct *p, *who, *best_task = NULL;
	struct mm_struct *mm, *best = NULL;
	u64 key, best_key = U64_MAX, now = sched_clock();
	unsigned long sp;
	unsigned int n, nsoon = 0;
	int i;

	wakes_get();
	rcu_read_lock();
	for_each_process(p) {
		mm = READ_ONCE(p->mm);
		if (mm && mm->context.atrans && mm->context.atrans->swap) {
			dg.sk_swapped++;
			continue;
		}
		if (!mm || mm == current->mm || !mm->context.atrans || !mm->context.atrans_kva)
			continue;
		if (direct && !block_direct(mm->context.atrans_kva))
			continue;	/* swapping it out frees none of the kernel's RAM */
		for (i = 0; i < nskip && skip[i] != mm; i++)
			;
		if (i < nskip || just_cancelled(mm) || !mm_idle(mm, &n, &sp, &key, &who, true))
			continue;
		dg.cand++;
		if ((key >> K_SHIFT) == K_SOON)
			nsoon++;
		/* background: only processes asleep (or stopped) long enough,
		 * and not about to wake */
		if (min_idle_ns && ((key >> K_SHIFT) == K_RUNNABLE || (key >> K_SHIFT) == K_SOON ||
				    ((key >> K_SHIFT) == K_BLOCKED &&
				     now - (key << 2) < min_idle_ns)))
			continue;
		if (key < best_key) {
			best_key = key;
			best = mm;
			best_task = p;
		}
	}
	if (best) {
		task_lock(best_task);
		if (best_task->mm != best || !mmget_not_zero(best))
			best = NULL;
		task_unlock(best_task);
	}
	rcu_read_unlock();
	if (best && nsoon && (best_key >> K_SHIFT) < K_SOON)
		st.soon++;		/* someone else instead */
	return best;
}

/*
 * Which pages of s's ranges to write: hash each one and compare it with the
 * kept copy's (k); dirty gets those that differ, each with a slot (its old
 * one, else a new one: one run for all of them if possible). Pages outside
 * the ranges lose their slots. 0, or -ENOSPC (no slots: nothing changed
 * but the hashes, whose ok bits are clear). Doesn't sleep.
 */
static int keep_plan(struct mm_struct *mm, struct rp2350_atrans_swap *s,
		     struct rp2350_atrans_keep *k, unsigned long kva, unsigned long *dirty,
		     unsigned long *ndirty)
{
	DECLARE_BITMAP(fresh, ATRANS_PAGES);
	unsigned int i, p, end, nfresh = 0;
	long base;
	u64 h;

	bitmap_zero(dirty, ATRANS_PAGES);
	bitmap_zero(fresh, ATRANS_PAGES);
	*ndirty = 0;
	for (p = 0, i = 0; p < k->npg; p++) {	/* not in a range: not kept */
		while (i < s->n && p >= s->ext[i].off + s->ext[i].pages)
			i++;
		if (i < s->n && p >= s->ext[i].off)
			continue;
		if (k->pg[p].slot != SW_NOSLOT)
			slot_free(k->pg[p].slot);
		k->pg[p].slot = SW_NOSLOT;
		clear_bit(p, k->ok);
		clear_bit(p, k->zero);
	}
	for (i = 0; i < s->n; i++)
		for (p = s->ext[i].off, end = p + s->ext[i].pages; p < end; p++) {
			unsigned long pa = kva + ((unsigned long)p << PAGE_SHIFT);

			h = page_hash(pa);
			if (test_bit(p, k->ok) && k->pg[p].hash == h) {
				if (test_bit(p, k->zero))
					st.out_zero++;
				continue;
			}
			k->pg[p].hash = h;
			if (k->pg[p].slot == SW_NOSLOT) {
				set_bit(p, fresh);
				nfresh++;
			}
			if (h == zero_hash && page_zero(pa)) {
				/* zeros: nothing to write (but a slot) */
				set_bit(p, k->zero);
				set_bit(p, k->ok);
				st.out_zero++;
				continue;
			}
			clear_bit(p, k->zero);
			clear_bit(p, k->ok);
			set_bit(p, dirty);
			(*ndirty)++;
		}
	if (!nfresh)
		return 0;
	base = slots_get(nfresh);		/* one run: sequential writes */
	if (base < 0 && keep_drop(mm) >= nfresh)
		base = slots_get(nfresh);
	for_each_set_bit(p, fresh, ATRANS_PAGES) {
		long sl = base >= 0 ? base++ : slots_get(1);

		if (sl < 0) {
			for_each_set_bit(p, fresh, ATRANS_PAGES)
				if (k->pg[p].slot != SW_NOSLOT) {
					slot_free(k->pg[p].slot);
					k->pg[p].slot = SW_NOSLOT;
				}
			return -ENOSPC;
		}
		k->pg[p].slot = sl;
	}
	return 0;
}

static void swap_kill(struct mm_struct *mm, const char *why);

/*
 * mm is swapped out (swap_spin held): no block now, and each of its tasks
 * swaps it back in on its way to user mode (rp2350_atrans_swap_user), if a
 * user access hasn't first.
 */
static void swap_commit(struct mm_struct *mm, struct rp2350_atrans_swap *s, unsigned long size)
{
	struct task_struct *g, *t;

	s->state = SW_SWAPPED;
	s->when = jiffies;
	mm->context.atrans->swap = s;
	set_block(mm, 0, 0);
	mm->total_vm = size >> PAGE_SHIFT;	/* its VSZ */
	atrans_rss_set(mm, MM_SWAPENTS, s->pages);
	rcu_read_lock();
	for_each_process_thread(g, t)
		if (t->mm == mm)
			set_tsk_thread_flag(t, TIF_NOTIFY_RESUME);
	rcu_read_unlock();
}

/* Swap mm out (swap_lock held, mm referenced). 0 or an error: it stays. */
static int swap_out(struct mm_struct *mm)
{
	DECLARE_BITMAP(dirty, ATRANS_PAGES);
	struct rp2350_atrans_mm *a = mm->context.atrans;
	struct rp2350_atrans_swap *s;
	struct rp2350_atrans_keep *k;
	struct task_struct *who;
	unsigned long kva, size, sp = 0, lo = ATRANS_WINDOW, ndirty, top;
	unsigned int ntasks, i;
	bool cancelled;
	u64 key, t0, t1, dt;
	int err;

	if (!down_write_trylock(&mm->mmap_lock))	/* (no mmap_write_trylock in 6.12) */
		return -EBUSY;
	err = -EBUSY;
	kva = mm->context.atrans_kva;
	size = mm->context.atrans_size;
	if (!a || !kva || a->swap)
		goto unlock;
	s = kzalloc(sizeof(*s), GFP_NOIO);
	/* the kept copy, big enough for everything up to brk or the highest
	 * mapping (the ranges below end there; the mmap lock keeps it so):
	 * allocated now, as nothing may sleep from mm_idle() on */
	top = PAGE_ALIGN(used_top(mm) - ATRANS_WINDOW) >> PAGE_SHIFT;
	top = min_t(unsigned long, top, size >> PAGE_SHIFT);
	k = s && sw.bdev && top <= ATRANS_PAGES ? keep_get(a, top) : NULL;
	if (!s || (sw.bdev && !k)) {
		kfree(s);
		err = -ENOMEM;
		goto unlock;
	}
	rcu_read_lock();
	if (!mm_idle(mm, &ntasks, &sp, &key, &who, false)) {
		rcu_read_unlock();
		kfree(s);
		goto unlock;
	}
	s->pid = task_tgid_nr(who);
	get_task_comm(s->comm, who);
	rcu_read_unlock();
	/* the stack from sp, as fork; all of it if several tasks share mm */
	if (ntasks == 1 && sp >= ATRANS_WINDOW && sp < a->stack_top)
		lo = sp & PAGE_MASK;
	s->clip = lo - ATRANS_WINDOW;
	atrans_for_each_used(mm, 0, add_ext, s);	/* sp 0: all of the stack */
	for (i = 0; i < s->n; i++)
		s->pages += s->ext[i].pages;
	s->size = size;
	if (s->n)
		s->need = (unsigned long)(s->ext[s->n - 1].off + s->ext[s->n - 1].pages) << PAGE_SHIFT;
	if (!s->pages || s->pages > ATRANS_PAGES || (s->need >> PAGE_SHIFT) > top) {
		pr_warn_ratelimited("rp2350-atrans-swap: %s[%d]: odd layout (%lu pages in %u ranges, ending at %lu KiB, brk %#lx, %lu KiB block), not swapped\n",
				    s->comm, s->pid, s->pages, s->n, s->need >> 10, mm->brk, size >> 10);
		st.odd++;
		kfree(s);
		err = -EINVAL;
		goto unlock;
	}
	/* Keep swap_in_size() large enough for every live thread's ARM_sp (e.g. a
	 * thread preempted between munmap() and exit() in musl's __unmapself()). */
	if (sp > ATRANS_WINDOW && sp <= ATRANS_WINDOW + size)
		s->need = max(s->need, PAGE_ALIGN(sp - ATRANS_WINDOW));

	/* the window's lines to PSRAM */
	sw_flush();

	/*
	 * The swap device first, the pages that changed. The compressed tier
	 * only without one, or when it is full: compressing costs this CPU
	 * (about 60 ms for 500 KiB, not preemptible), while the card's I/O runs
	 * on core 1, and on the board compressed-first made wake-ups 6x later
	 * (docs/atrans-swap.md).
	 */
	if (sw.bdev) {
		t0 = ktime_get_ns();
		err = keep_plan(mm, s, k, kva, dirty, &ndirty);
		t1 = ktime_get_ns();
		st.hash_ns += t1 - t0;
		if (!err)
			goto device;
		st.nospace++;
		if (err != -ENOSPC || !READ_ONCE(zs.max)) {
			kfree(s);
			goto unlock;
		}
	}

	/*
	 * Compressed, in place: nothing sleeps until it is committed. Not if
	 * it didn't fit last time and hasn't run since (the same data, so
	 * the same image): reclaim would compress and restore it on every
	 * pass, all of it CPU time no one else gets.
	 */
	if (READ_ONCE(zs.max) && a->zkey == key &&
	    a->zneed > (zs.max > zs.used ? zs.max - zs.used : 0)) {
		zs.skip++;
		kfree(s);
		err = -E2BIG;
		goto unlock;
	}
	if (READ_ONCE(zs.max)) {
		t0 = ktime_get_ns();
		err = z_out(s, kva);
		sw_flush();		/* the image (or the pages put back) to PSRAM */
		dt = ktime_get_ns() - t0;
		if (!err) {
			spin_lock_irq(&swap_spin);
			s->zkva = kva;
			swap_commit(mm, s, size);
			spin_unlock_irq(&swap_spin);
			zs.used += s->zsize;
			sw_unload(kva);
			block_trim(kva, size, s->zsize);	/* the rest of the block goes back */
			count_vm_events(PSWPOUT, s->pages);
			zs.outs++;
			zs.out_pages += s->pages;
			zs.out_ns += dt;
			rp2350_atrans_text_out(mm);	/* its text may go too */
			goto unlock;
		}
		if (err == -EIO) {
			/* z_restore couldn't decompress what z_out had just
			 * written: never seen, and its memory is garbage now */
			WARN_ON_ONCE(1);
			spin_lock_irq(&swap_spin);
			a->swap = s;
			spin_unlock_irq(&swap_spin);
			swap_kill(mm, "compressed swap-out failed to restore it");
			err = 0;
			goto unlock;
		}
		if (err == -E2BIG) {
			a->zkey = key;
			a->zneed = s->zsize;
			zs.fail_ns += dt;
		}
	}
	kfree(s);
	err = err ?: -ENOSPC;
	goto unlock;

device:
	/* nothing slept between mm_idle() and here: no task of mm has run */
	spin_lock_irq(&swap_spin);
	s->state = SW_OUT;
	a->swap = s;
	spin_unlock_irq(&swap_spin);

	/*
	 * Write, but leave ATRANS4 as it is: if a task of the victim wakes
	 * and cancels this, it goes on in this block, and it may be switched
	 * in without a switch_mm (a kernel thread, the background worker say,
	 * had borrowed its mm), so emptying the window here would leave it
	 * running with none. Nothing writes through the window meanwhile
	 * unless the victim runs, and then the copy is thrown away.
	 */
	err = keep_rw(s, k, REQ_OP_WRITE, kva, dirty);
	sw_flush();			/* drop the lines the I/O left under kva */
	dt = ktime_get_ns() - t1;

	spin_lock_irq(&swap_spin);
	cancelled = err || s->state == SW_CANCEL;
	if (cancelled)
		a->swap = NULL;
	else
		swap_commit(mm, s, size);
	spin_unlock_irq(&swap_spin);
	if (cancelled) {
		if (err) {
			st.ioerr++;
		} else {
			st.cancels++;
			recancel_mm[recancel_i].mm = mm;
			recancel_mm[recancel_i].t = jiffies;
			recancel_i = (recancel_i + 1) % ARRAY_SIZE(recancel_mm);
		}
		/* the dirty pages' slots stay, their ok bits clear: the
		 * process ran on, and a slot may be half written */
		kfree(s);
		err = err ?: -EAGAIN;
		goto unlock;
	}
	bitmap_or(k->ok, k->ok, dirty, ATRANS_PAGES);	/* every page of it is in swap now */
	sw_unload(kva);		/* swapped out: the window must not show the freed block */
	block_free(kva, size);
	rp2350_atrans_text_out(mm);	/* its text may go too */
	count_vm_events(PSWPOUT, ndirty);
	st.outs++;
	st.out_pages += ndirty;
	st.out_kept += s->pages - ndirty;
	st.out_ns += dt;
	st.out_max = max(st.out_max, dt);
	err = 0;
unlock:
	mmap_write_unlock(mm);
	return err;
}

/* Swap one process out. swap_lock held. min_idle_ns: only processes that
 * have slept that long (0: any). direct: only one whose block is in the
 * kernel's RAM (the kernel's side needs pages, not high pool space). */
static bool reclaim_one(unsigned long min_idle_ns, bool direct)
{
	struct mm_struct *skip[8], *mm;
	int nskip = 0, err;

	while (nskip < ARRAY_SIZE(skip)) {
		mm = pick_victim(skip, nskip, min_idle_ns, direct);
		if (!mm)
			break;
		skip[nskip++] = mm;
		err = swap_out(mm);
		mmput(mm);		/* may be the last: exit_mmap, swap_exit */
		if (!err)
			return true;
	}
	return false;
}

#define SW_MAXCAND	24

struct cand {
	struct task_struct *task;	/* referenced */
	struct mm_struct *mm;		/* (identity only) */
	unsigned long kva, pages;	/* its block when looked at */
	unsigned int in;		/* pages of it in the window */
};

/*
 * The ATRANS pool's way (rp2350-atrans-pool.c): compaction there makes any
 * free space usable, so swapping out candidates whose blocks are in the pool
 * until it has `pages` free in all also works. Taken (c[i].in set) when it
 * costs fewer pages than the cheapest contiguous window.
 */
static bool rp2350_pool_option(struct cand *c, unsigned int nc, unsigned long pages,
			       unsigned long bestcost)
{
	unsigned long kva[SW_MAXCAND], np[SW_MAXCAND], pc;
	bool pick[SW_MAXCAND] = { false };
	unsigned int i;

	for (i = 0; i < nc; i++) {
		kva[i] = c[i].kva;
		np[i] = c[i].pages;
	}
	pc = atrans_pool_pick(pages, kva, np, nc, pick);
	if (!pc || pc == ULONG_MAX || pc >= bestcost)
		return false;
	for (i = 0; i < nc; i++)
		c[i].in = pick[i];
	return true;
}

/*
 * Make room for a block of `pages` contiguous pages. Freeing total memory
 * is not enough: the block has to be one physically contiguous run. So
 * classify every page of the zone as free (a free buddy block), part of
 * the block of an idle process (a swap-out candidate, as pick_victim), or
 * anything else (kernel memory, page cache, FDPIC programs, shared text,
 * running processes: pinned). The best window is the run of `pages` pages
 * without a pinned page whose overlapping candidates have the fewest pages
 * between them; swap those out. Returns the number swapped out; 0 with
 * *none set when no such window exists (swapping can't help), 0 with
 * *none clear when the window is free already (a watermark said no: free
 * memory elsewhere instead).
 */
static int reclaim_for_pass(unsigned long pages, bool *none, bool avoid_soon, unsigned int *nsoon)
{
	struct zone *zone = NULL, *z;
	unsigned long start, end, nr, pfn, flags, e, cost = 0, best = ULONG_MAX, bestcost = ULONG_MAX;
	unsigned int cnt[SW_MAXCAND] = { 0 }, pinned = 0, nc = 0, i, done = 0;
	struct task_struct *p, *who;
	struct mm_struct *mm;
	struct cand *c;
	unsigned long sp;
	unsigned int n;
	u8 *cls;			/* 0: pinned, 1: free, 2 + i: candidate i */
	u64 key;

	*none = true;
	for_each_populated_zone(z) {
		zone = z;		/* nommu, flat: one zone */
		break;
	}
	if (!zone)
		return 0;
	start = zone->zone_start_pfn;
	end = zone_end_pfn(zone);
	nr = end - start;
	if (pages > nr)
		return 0;
	cls = kzalloc(nr, GFP_NOIO);
	c = kcalloc(SW_MAXCAND, sizeof(*c), GFP_NOIO);
	if (!cls || !c) {
		*none = false;
		goto out;
	}

	rcu_read_lock();
	for_each_process(p) {
		mm = READ_ONCE(p->mm);
		if (nc == SW_MAXCAND)
			break;
		if (mm && mm->context.atrans && mm->context.atrans->swap) {
			dg.sk_swapped++;
			continue;
		}
		if (!mm || mm == current->mm || !mm->context.atrans || !mm->context.atrans_kva)
			continue;
		for (i = 0; i < nc && c[i].mm != mm; i++)
			;
		if (i < nc || !mm_idle(mm, &n, &sp, &key, &who, true))
			continue;
		if ((key >> K_SHIFT) == K_SOON) {
			(*nsoon)++;
			if (avoid_soon)
				continue;
		}
		dg.cand++;
		get_task_struct(p);
		c[nc].task = p;
		c[nc].mm = mm;
		c[nc].kva = mm->context.atrans_kva;
		c[nc].pages = mm->context.atrans_size >> PAGE_SHIFT;
		nc++;
	}
	rcu_read_unlock();

	drain_local_pages(zone);
	spin_lock_irqsave(&zone->lock, flags);
	for (pfn = start; pfn < end; ) {
		struct page *pg = pfn_to_page(pfn);
		unsigned long k, o;

		if (!PageBuddy(pg)) {
			pfn++;
			continue;
		}
		o = 1UL << page_private(pg);	/* buddy_order() */
		for (k = 0; k < o && pfn + k < end; k++)
			cls[pfn + k - start] = 1;
		pfn += o;
	}
	spin_unlock_irqrestore(&zone->lock, flags);
	atrans_pool_mark_free(cls, start, end);		/* the ATRANS pool's free pages */
	for (i = 0; i < nc; i++) {
		if (!block_direct(c[i].kva))
			continue;	/* the high pool: rp2350_pool_option only */
		for (pfn = virt_to_pfn((void *)c[i].kva); pfn < virt_to_pfn((void *)c[i].kva) + c[i].pages; pfn++)
			if (pfn >= start && pfn < end)
				cls[pfn - start] = 2 + i;
	}

	/* sliding window: no pinned page, least candidate pages to swap out */
	for (e = 0; e < nr; e++) {
		u8 a = cls[e];

		if (!a)
			pinned++;
		else if (a >= 2 && !cnt[a - 2]++)
			cost += c[a - 2].pages;
		if (e >= pages) {
			u8 r = cls[e - pages];

			if (!r)
				pinned--;
			else if (r >= 2 && !--cnt[r - 2])
				cost -= c[r - 2].pages;
		}
		if (e + 1 >= pages && !pinned && cost < bestcost) {
			bestcost = cost;
			best = e + 1 - pages;
		}
	}
	if (rp2350_pool_option(c, nc, pages, bestcost)) {
		*none = false;		/* the ATRANS pool, compacted, is cheaper */
		goto swap;
	}
	if (best == ULONG_MAX)
		goto out;		/* swapping can't make such a run */
	*none = false;
	for (e = best; e < best + pages; e++)
		if (cls[e] >= 2)
			c[cls[e] - 2].in++;
swap:
	for (i = 0; i < nc; i++) {
		if (!c[i].in)
			continue;
		mm = NULL;
		task_lock(c[i].task);
		if (c[i].task->mm == c[i].mm && mmget_not_zero(c[i].mm))
			mm = c[i].mm;
		task_unlock(c[i].task);
		if (!mm)
			continue;
		if (!swap_out(mm))
			done++;
		mmput(mm);		/* may be the last: exit_mmap, swap_exit */
	}
	if (done)
		st.targeted++;
out:
	if (c)
		for (i = 0; i < nc; i++)
			put_task_struct(c[i].task);
	kfree(c);
	kfree(cls);
	return done;
}

/*
 * Make a run of `pages` free by swapping out what is in the way: first
 * without the processes about to wake (wakes_soon), then, if that can't,
 * with them.
 */
static int reclaim_for(unsigned long pages, bool *none)
{
	unsigned int nsoon = 0;
	int done;

	wakes_get();
	done = reclaim_for_pass(pages, none, true, &nsoon);
	if (done && nsoon)
		st.soon++;
	if (!done && nsoon)
		done = reclaim_for_pass(pages, none, false, &nsoon);
	return done;
}

/*
 * block_alloc() found no room for a block of `size` bytes: swap out the
 * idle processes whose blocks stand in the way of the cheapest contiguous
 * run (reclaim_for), or, if that run is free already but a watermark
 * refused it, the process that ran least recently. block_alloc retries
 * while this returns true. Called from exec, fork, growth and swap-in, all
 * in process context.
 */
bool rp2350_atrans_swap_reclaim(unsigned long size)
{
	bool took, ok = false, none;

	if (!swap_on() || READ_ONCE(draining))
		return false;
	took = swap_get();
	memset(&dg, 0, sizeof(dg));
	dg.rf = dg.ro = dg.none = -1;
	if (swap_on() && !draining) {
		dg.rf = reclaim_for(size >> PAGE_SHIFT, &none);
		dg.none = none;
		ok = dg.rf > 0;
		if (!ok && !none)
			ok = (dg.ro = reclaim_one(0, true));
	}
	if (!ok)
		st.nomem++;
	swap_put(took);
	return ok;
}

int rp2350_atrans_swap_diag(char *buf, int len)
{
	if (!swap_on())
		return scnprintf(buf, len, "no swap");
	return scnprintf(buf, len, "reclaim_for %d (none %d), reclaim_one %d; %u candidates, passed over: %u swapped out, %u just cancelled, %u busy, %u in exec, %u new, %u just swapped in, %u waking soon",
			 dg.rf, dg.none, dg.ro, dg.cand, dg.sk_swapped, dg.sk_cancel, dg.sk_busy,
			 dg.sk_exec, dg.sk_new, dg.sk_recent, dg.sk_soon);
}

/* ---- swap in ---------------------------------------------------------------------- */

static unsigned long free_kb(void)
{
	return global_zone_page_state(NR_FREE_PAGES) << (PAGE_SHIFT - 10);
}

/*
 * mm's data can't come back: mark it DEAD (its slots go back now), log why,
 * and kill every task using it. They exit without memory: access_ok fails
 * for a process with no block, so the exit path can't touch the window.
 * swap_lock held.
 */
static void swap_kill(struct mm_struct *mm, const char *why)
{
	struct rp2350_atrans_swap *s = mm->context.atrans->swap;
	struct task_struct *g, *t;
	unsigned long flags;

	pr_warn("rp2350-atrans-swap: %s[%d] (%lu KiB in swap) killed: %s (%lu KiB free, swap %lu of %lu KiB used)\n",
		s->comm, s->pid, s->pages << (PAGE_SHIFT - 10), why, free_kb(),
		sw.used << (PAGE_SHIFT - 10), sw.nslots << (PAGE_SHIFT - 10));
	keep_free(mm->context.atrans);
	z_free(s);
	s->n = 0;
	s->pages = 0;
	spin_lock_irqsave(&swap_spin, flags);
	s->state = SW_DEAD;
	spin_unlock_irqrestore(&swap_spin, flags);
	atrans_rss_set(mm, MM_SWAPENTS, 0);
	rcu_read_lock();
	for_each_process_thread(g, t)
		if (t->mm == mm)
			send_sig(SIGKILL, t, 1);
	rcu_read_unlock();
	st.killed++;
}

/*
 * Bring mm back (swap_lock held): a block (block_alloc may swap others
 * out), the data read into it. For current, the window is loaded at once;
 * for another process (swapoff) the state becomes LOAD and its own hook
 * loads its window when it next runs: it may be switched in without a
 * switch_mm (same mm as a kernel thread had borrowed), so this can't be
 * left to switch_mm. 0: resident now; -ENOMEM: no room; -EIO: its data is
 * lost (the caller kills it).
 */
static unsigned long swap_in_size(struct rp2350_atrans_swap *s)
{
	return min(s->size, PAGE_ALIGN(s->need + ATRANS_SLACK));
}

static int swap_in(struct mm_struct *mm)
{
	struct rp2350_atrans_mm *a = mm->context.atrans;
	struct rp2350_atrans_swap *s = a ? a->swap : NULL;
	bool self = mm == current->mm;
	unsigned long kva, flags, size;
	unsigned int prev;
	u64 t0, dt;
	int err;

	if (!s || s->state != SW_SWAPPED)
		return 0;
	/* its text first, if it was evicted (it is then kept: the process
	 * counts as in from here, even if its data has to wait). Release
	 * swap_lock around text_load() so lock order stays strictly
	 * load_mutex -> swap_lock (text_load's block_alloc may reclaim). */
	if (rp2350_atrans_text_needs_in(mm)) {
		bool held = swap_owner == current;

		if (held)
			swap_put(true);
		err = rp2350_atrans_text_in(mm);
		if (held)
			swap_get();
		if (err)
			return err;
		if (!sw.bdev)
			return -ENODEV;
		s = a->swap;
		if (!s || s->state != SW_SWAPPED)
			return 0;
	}
	/* what it uses plus slack, as a fork child gets: a block grown
	 * for a peak long past comes back at the size it needs now */
	size = swap_in_size(s);
	prev = atrans_alloc_begin(false);
	kva = block_alloc(size);	/* may swap others out */
	atrans_alloc_end(prev);
	if (!kva)
		return -ENOMEM;
	t0 = ktime_get_ns();
	/* (block_alloc may have moved the image: zkva is read now) */
	err = s->zkva ? z_in(s, kva) : keep_rw(s, a->keep, REQ_OP_READ, kva, NULL);
	sw_flush();		/* the data to PSRAM, no lines left under kva */
	dt = ktime_get_ns() - t0;
	if (err) {
		st.ioerr++;
		block_free(kva, size);
		return -EIO;
	}
	if (sw_verify && !s->zkva && a->keep) {
		struct rp2350_atrans_keep *k = a->keep;
		unsigned int i, p, end, bad = 0;

		for (i = 0; i < s->n; i++)
			for (p = s->ext[i].off, end = p + s->ext[i].pages; p < end; p++) {
				unsigned long pa = kva + ((unsigned long)p << PAGE_SHIFT);
				u64 h = page_hash(pa);

				if (h == k->pg[p].hash && test_bit(p, k->ok))
					continue;
				if (bad++ < 8)
					pr_err("rp2350-atrans-swap: VERIFY %s[%d]: page %u (range %u: %u+%u) slot %u ok %d hash %016llx kept %016llx%s\n",
					       s->comm, s->pid, p, i, s->ext[i].off, s->ext[i].pages,
					       k->pg[p].slot, test_bit(p, k->ok), h, k->pg[p].hash,
					       memchr_inv(block_direct(pa) ? (void *)pa : notrans(pa), 0,
							  PAGE_SIZE) ? "" : " (zeros)");
			}
		if (bad)
			pr_err("rp2350-atrans-swap: VERIFY %s[%d]: %u of %lu pages wrong, %u ranges\n",
			       s->comm, s->pid, bad, s->pages, s->n);
	}
	if (s->zkva) {
		zs.ins++;
		zs.in_pages += s->pages;
		zs.in_ns += dt;
		z_free(s);
	} else {
		st.ins++;
		st.in_pages += s->pages;
		st.in_ns += dt;
		st.in_max = max(st.in_max, dt);
	}
	/* (the slots stay: the kept copy, matching what was just read) */
	spin_lock_irqsave(&swap_spin, flags);
	set_block(mm, kva, size);
	atrans_rss_set(mm, MM_SWAPENTS, 0);
	if (self)
		a->swap = NULL;
	else
		s->state = SW_LOAD;
	spin_unlock_irqrestore(&swap_spin, flags);
	if (atrans_pool_has(kva))
		atrans_pool_own(kva, mm, NULL);
	recent[recent_i].mm = mm;
	recent[recent_i].t = jiffies;
	recent_i = (recent_i + 1) % ARRAY_SIZE(recent);
	count_vm_events(PSWPIN, s->pages);
	if (self) {
		kfree(s);
		ensure_loaded(mm);
	}
	return 0;
}

/*
 * swapoff brought mm back (state LOAD) while one of its tasks was off the
 * CPU: take the record and load the window. True if it did.
 */
static bool finish_load(struct mm_struct *mm)
{
	struct rp2350_atrans_mm *a = mm->context.atrans;
	struct rp2350_atrans_swap *s;
	unsigned long flags;

	spin_lock_irqsave(&swap_spin, flags);
	s = a->swap;
	if (s && s->state == SW_LOAD)
		a->swap = NULL;
	else
		s = NULL;
	spin_unlock_irqrestore(&swap_spin, flags);
	if (!s)
		return false;
	kfree(s);
	ensure_loaded(mm);
	return true;
}

/*
 * End of schedule() and preempt_schedule_common() (kernel/sched/core.c):
 * only what can't wait and costs nothing. The window must show current's
 * block; a swap-out in progress is cancelled (current runs on in the
 * block, which is still intact); a process swapoff brought back gets its
 * window. A swapped-out process is NOT brought back here: the task may
 * have gone to sleep holding any lock (a superblock's s_umount, a bio
 * submission, ...), and the swap-in allocates, reclaims and does I/O. It
 * comes back when it first needs its memory: a user access
 * (rp2350_atrans_access_ok and friends), its mmap hooks, or the way back
 * to user mode (rp2350_atrans_swap_user), whichever comes first.
 */
void rp2350_atrans_swap_resume(void)
{
	struct mm_struct *mm = current->mm;
	struct rp2350_atrans_mm *a;
	struct rp2350_atrans_swap *s;
	unsigned long flags;
	int state = 0;

	if (!mm)
		return;
	/*
	 * switch_mm skips a switch to the mm a kernel thread had borrowed
	 * (prev->active_mm == next->mm), and if that kernel thread moved the
	 * block meanwhile (the ATRANS pool's shrinker compacting, from
	 * kswapd say) or unloaded it, the task would come back to an empty
	 * or stale window: a HardFault on its way to user mode.
	 */
	if (mm_ofs(mm)) {
		/* an offset process has no window: the user accessors' base
		 * and its MPU regions, if its block moved meanwhile */
		if (mm->context.atrans_kva &&
		    rp2350_ofs_delta != mm->context.atrans_kva - ATRANS_WINDOW)
			ofs_load(mm);
	} else if (mm->context.atrans_kva && READ_ONCE(loaded) != mm->context.atrans_kva) {
		st.reloads++;
		pr_info_ratelimited("rp2350-atrans-swap: %s[%d]: window reloaded (%#lx, was %#lx)\n",
				    current->comm, task_pid_nr(current), mm->context.atrans_kva, loaded);
		ensure_loaded(mm);
	}
	if (test_thread_flag(TIF_ATRANS_SWAP))
		return;
	a = mm->context.atrans;
	if (!a || !READ_ONCE(a->swap))
		return;
	spin_lock_irqsave(&swap_spin, flags);
	s = a->swap;
	if (s) {
		if (s->state == SW_OUT)
			s->state = SW_CANCEL;
		state = s->state;
	}
	spin_unlock_irqrestore(&swap_spin, flags);
	if (state == SW_LOAD)
		finish_load(mm);
	else if (state == SW_DEAD)
		send_sig(SIGKILL, current, 1);	/* (it is already) */
}

/* how long a task waits for room before giving up (x 100 ms) */
#define SW_WAIT_LOCKED	30	/* mmap hooks: then ENOMEM, it stays in swap */
#define SW_WAIT_UACCESS	100	/* a user access: then it is killed */

/*
 * Bring current's process back in, if it is swapped out: a block (which
 * may swap others out), the data read into it, the window loaded. `how`
 * says who asks and so what to do when there is no room:
 *
 * ATRANS_SWIN_USER: the way back to user mode. No locks held, so it waits
 *   as long as it takes, killable. This is where most processes come back.
 * ATRANS_SWIN_UACCESS: a user access inside a syscall (copy_to_user after
 *   the read() it slept in, say), like a page fault with an MMU. It may
 *   hold locks others need, so after SW_WAIT_UACCESS it is killed, with a
 *   log line. Not from atomic context (pagefault_disable, interrupts).
 * ATRANS_SWIN_LOCKED: its own mmap hooks (brk, mmap, munmap, fork) with
 *   its mmap lock held: after SW_WAIT_LOCKED the call fails with ENOMEM,
 *   and the process stays safely in swap.
 *
 * 0: resident (or not swapped out). Otherwise an error: -EFAULT (killed,
 * dying, its data lost, or atomic context), -ENOMEM, -EINTR (killed while
 * waiting).
 */
int rp2350_atrans_swap_self(int how)
{
	struct mm_struct *mm = current->mm;
	struct rp2350_atrans_mm *a = mm ? mm->context.atrans : NULL;
	int err = 0, tries;

	if (!a || !READ_ONCE(a->swap))
		return 0;
	if (mm->context.atrans_kva) {
		finish_load(mm);	/* (LOAD: swapoff brought it back) */
		return 0;		/* resident: OUT and CANCEL leave the block */
	}
	if (test_thread_flag(TIF_ATRANS_SWAP))
		return -EFAULT;		/* swap code itself: never its own process */
	if (how != ATRANS_SWIN_USER &&
	    (pagefault_disabled() || in_interrupt() || irqs_disabled()))
		return -EFAULT;		/* the caller retries from a context that may sleep */
	if (current->flags & PF_EXITING)
		return -EFAULT;		/* clear_child_tid on the way out: not worth it */
	swap_get();
	for (tries = 0;; tries++) {
		struct rp2350_atrans_swap *s = a->swap;

		if (!s || mm->context.atrans_kva)
			break;		/* another task of it brought it back */
		if (s->state == SW_DEAD) {
			err = -EFAULT;
			break;
		}
		if (s->state != SW_SWAPPED)
			break;		/* LOAD: below */
		/* never seen: swap I/O from inside a bio submission would
		 * only be queued behind it, never issued */
		if (WARN_ON_ONCE(current->bio_list)) {
			swap_kill(mm, "swap-in inside a bio submission");
			err = -EFAULT;
			break;
		}
		err = swap_in(mm);
		if (!err)
			break;
		if (err == -EIO) {
			swap_kill(mm, "swap read error");
			err = -EFAULT;
			break;
		}
		if (fatal_signal_pending(current)) {
			err = -EINTR;
			break;
		}
		if (how == ATRANS_SWIN_LOCKED && tries >= SW_WAIT_LOCKED) {
			err = -ENOMEM;
			break;
		}
		if (how == ATRANS_SWIN_UACCESS && tries >= SW_WAIT_UACCESS) {
			swap_kill(mm, "no room to swap it back in");
			err = -EFAULT;
			break;
		}
		st.retries++;
		if (!tries || !(tries % 300))
			pr_info("rp2350-atrans-swap: %s[%d] waits for a %lu KiB block (%lu KiB free)%s\n",
				current->comm, task_pid_nr(current), swap_in_size(s) >> 10, free_kb(),
				how == ATRANS_SWIN_USER ? "" : how == ATRANS_SWIN_LOCKED ?
				" in brk/mmap/fork" : " in a syscall");
		/* (TIF_ATRANS_SWAP stays set: the sleep doesn't recurse) */
		swap_owner = NULL;
		mutex_unlock(&swap_lock);
		schedule_timeout_killable(HZ / 10);
		mutex_lock(&swap_lock);
		swap_owner = current;
	}
	finish_load(mm);		/* swapoff brought it back meanwhile */
	swap_put(true);
	if (!err && !mm->context.atrans_kva)
		err = -EFAULT;
	return err;
}

/*
 * resume_user_mode_work() (include/linux/resume_user_mode.h, patched by
 * apply.sh): TIF_NOTIFY_RESUME, which swap-out sets on each task of its
 * victim. The exception return writes the frame below the user sp, so the
 * block must be back before then. If it can't be (killed meanwhile, its
 * data lost), the flag stays set: the loop in do_work_pending() delivers
 * the fatal signal first and never gets back here.
 */
void rp2350_atrans_swap_user(void)
{
	struct mm_struct *mm = current->mm;

	if (!mm || !mm->context.atrans || !READ_ONCE(mm->context.atrans->swap))
		return;
	if (rp2350_atrans_swap_self(ATRANS_SWIN_USER) && !mm->context.atrans_kva)
		set_thread_flag(TIF_NOTIFY_RESUME);
}

/*
 * swapoff (swap_lock held, draining set): bring every swapped-out process
 * back. One whose data can't be read (the card is gone) is killed with a
 * log line. One that doesn't fit is killed too, with the reason
 * `force_why` ("off force", or the device is gone), if that is set;
 * otherwise swapoff fails with EBUSY and swap stays on. Returns the number
 * that are still swapped out.
 */
static int swap_drain(const char *force_why)
{
	struct task_struct *p, *who;
	struct mm_struct *mm, *skip[16];
	unsigned int nskip = 0, i, left = 0;
	int err;

	for (;;) {
		who = NULL;
		mm = NULL;
		rcu_read_lock();
		for_each_process(p) {
			struct mm_struct *m = READ_ONCE(p->mm);
			struct rp2350_atrans_swap *s;

			if (!m || !m->context.atrans)
				continue;
			s = m->context.atrans->swap;
			if (!s || s->state != SW_SWAPPED || s->zkva)
				continue;	/* (compressed ones don't need the device) */
			for (i = 0; i < nskip && skip[i] != m; i++)
				;
			if (i < nskip)
				continue;
			task_lock(p);
			if (p->mm == m && mmget_not_zero(m))
				mm = m;
			task_unlock(p);
			if (mm)
				break;
		}
		rcu_read_unlock();
		if (!mm)
			break;
		err = swap_in(mm);
		if (!err) {
			st.drained++;
		} else if (err == -EIO) {
			swap_kill(mm, "swapoff, and its data can't be read back");
		} else if (force_why) {
			swap_kill(mm, force_why);
		} else {
			left++;
			if (nskip < ARRAY_SIZE(skip))
				skip[nskip++] = mm;
		}
		mmput(mm);		/* may be the last: exit_mmap, swap_exit */
		if (nskip == ARRAY_SIZE(skip))
			break;
	}
	return left;
}

/* ---- exit, /proc/<pid>/cmdline etc. ----------------------------------------------- */

/* exit_mmap (rp2350_atrans_exit): free a process's swap record and slots */
void rp2350_atrans_swap_exit(struct mm_struct *mm)
{
	struct rp2350_atrans_mm *a = mm->context.atrans;
	struct rp2350_atrans_swap *s;
	bool took;

	if (!a || (!a->swap && !a->keep))
		return;
	took = swap_get();
	s = a->swap;
	a->swap = NULL;
	keep_free(a);
	if (s)
		z_free(s);
	kfree(s);
	swap_put(took);
}

/*
 * access_remote_vm on a swapped-out process (rp2350_atrans_access, mmap
 * read lock held): read straight from swap, so ps and /proc/<pid>/cmdline
 * don't bring processes back. Writes fail. Stops at the first page that is
 * not in swap.
 */
int rp2350_atrans_swap_access(struct mm_struct *mm, unsigned long addr, void *buf, int len,
			      int write)
{
	struct rp2350_atrans_mm *a = mm->context.atrans;
	struct rp2350_atrans_swap *s;
	struct page *page = NULL;
	unsigned long kva, off, pg, slot, n;
	int done = 0;
	unsigned int i;
	bool took;

	if (write || len <= 0 || addr < ATRANS_WINDOW || addr >= ATRANS_WEND)
		return 0;
	took = swap_get();
	kva = mm->context.atrans_kva;
	s = a ? a->swap : NULL;
	if (kva) {
		/* swapped back in meanwhile */
		len = min_t(unsigned long, len, ATRANS_WINDOW + mm->context.atrans_size - addr);
		if (addr >= ATRANS_WINDOW + mm->context.atrans_size)
			len = 0;
		if (len > 0)
			memcpy(buf, loaded == kva ? (void *)addr :
			       notrans(kva) + (addr - ATRANS_WINDOW), len);
		done = len;
		goto out;
	}
	if (s && s->state == SW_SWAPPED && s->zkva) {
		st.remote++;
		while (done < len) {
			off = addr + done - ATRANS_WINDOW;
			pg = off >> PAGE_SHIFT;
			for (i = 0, slot = 0; i < s->n; slot += s->ext[i].pages, i++)
				if (pg >= s->ext[i].off && pg < s->ext[i].off + s->ext[i].pages)
					break;
			if (i == s->n || z_get(s, s->zkva, slot + pg - s->ext[i].off))
				break;
			n = min_t(unsigned long, len - done, PAGE_SIZE - (off & ~PAGE_MASK));
			memcpy(buf + done, zs.src + (off & ~PAGE_MASK), n);
			done += n;
		}
		goto out;
	}
	if (!s || s->state != SW_SWAPPED || !sw.bdev)
		goto out;
	page = alloc_page(GFP_KERNEL);
	if (!page)
		goto out;
	st.remote++;
	while (done < len) {
		off = addr + done - ATRANS_WINDOW;
		pg = off >> PAGE_SHIFT;
		for (i = 0; i < s->n; i++)
			if (pg >= s->ext[i].off && pg < s->ext[i].off + s->ext[i].pages)
				break;
		if (i == s->n || !a->keep || pg >= a->keep->npg)
			break;
		slot = a->keep->pg[pg].slot;
		if (test_bit(pg, a->keep->zero))
			clear_page(page_address(page));
		else if (slot == SW_NOSLOT ||
			 swap_rw(REQ_OP_READ, (unsigned long)page_address(page), slot, 1))
			break;
		n = min_t(unsigned long, len - done, PAGE_SIZE - (off & ~PAGE_MASK));
		memcpy(buf + done, page_address(page) + (off & ~PAGE_MASK), n);
		done += n;
	}
	__free_page(page);
out:
	swap_put(took);
	return done;
}

/*
 * For the ATRANS pool's shrinker and rp2350_alloc_exact(): the kernel side
 * is short of memory and the pool has no free space to lend. Swap out the
 * process that slept longest, so that its block's room can be lent (or, for
 * a block outside the pool, its pages are free): an idle session goes to the
 * card instead of the OOM killer taking something. An allocation is waiting
 * (direct reclaim, an FDPIC mmap): any process, the longest asleep first.
 *
 * The swap lock is mostly held across one swap-in or swap-out's card I/O
 * (up to about 400 ms): giving up at once would miss exactly the times
 * memory is tightest (sessions coming back). So wait for it, up to
 * LEND_WAIT_MS, by polling with trylock: if current holds something the holder needs (an
 * mmap lock: with the swap lock held those are only trylocked; the pool
 * mutex: the shrinker takes it only after this), the holder isn't stuck
 * behind us, and the wait just ends. In swap code, or killed: no wait.
 * Reclaim calls the shrinker over and over: after a wait timed out, the
 * next second only trylocks, so one stall stays one LEND_WAIT_MS.
 */
#define LEND_WAIT_MS	400

static unsigned long lend_nowait_until;

bool rp2350_atrans_swap_out_idle(void)
{
	unsigned long until;
	bool ok = false;

	if (!swap_on() || swap_owner == current)
		return false;
	if (!mutex_trylock(&swap_lock)) {
		if (test_thread_flag(TIF_ATRANS_SWAP) || fatal_signal_pending(current) ||
		    irqs_disabled() || time_before(jiffies, READ_ONCE(lend_nowait_until)))
			return false;
		until = jiffies + msecs_to_jiffies(LEND_WAIT_MS);
		do {
			if (time_after(jiffies, until) || fatal_signal_pending(current)) {
				st.lend_timeouts++;
				WRITE_ONCE(lend_nowait_until, jiffies + HZ);
				return false;
			}
			msleep(10);
		} while (!mutex_trylock(&swap_lock));
		st.lend_waits++;
	}
	set_thread_flag(TIF_ATRANS_SWAP);
	swap_owner = current;
	if (swap_on())
		ok = reclaim_one(0, true);
	swap_put(true);
	if (ok)
		st.lend++;
	return ok;
}

/* ---- background: swap out long sleepers when free memory is low ------------------ */

static void low_work_fn(struct work_struct *w);
static DECLARE_DELAYED_WORK(low_work, low_work_fn);

static void low_work_fn(struct work_struct *w)
{
	/* free pages, and the ATRANS pool's free space (it lends it out) */
	unsigned long free_kb = (global_zone_page_state(NR_FREE_PAGES) << (PAGE_SHIFT - 10)) +
				(atrans_pool_free_bytes() >> 10);
	bool took;

	if (!low_kb)
		return;
	if (free_kb < low_kb && swap_on()) {
		took = swap_get();
		if (swap_on() && !draining && reclaim_one((u64)low_age * NSEC_PER_SEC, false))
			st.background++;
		swap_put(took);
	}
	schedule_delayed_work(&low_work, HZ);
}

/* ---- /proc/atrans-swap: start, stop, statistics ------------------------------------ */

/* A swap file: map its pages to device sectors once (as swapon does), so
 * the I/O bypasses the filesystem. Every page must be 8 contiguous
 * sectors; runs of pages that are also contiguous are merged. */
static int map_file(struct inode *inode, unsigned long pages)
{
	unsigned int bits = inode->i_blkbits, per = PAGE_SIZE >> bits, j;
	unsigned long p, cap = 16;
	struct swrun *r;

	sw.runs = kvmalloc_array(cap, sizeof(*sw.runs), GFP_KERNEL);
	if (!sw.runs)
		return -ENOMEM;
	sw.nruns = 0;
	for (p = 0; p < pages; p++) {
		sector_t b0 = (sector_t)p * per, b, sec;

		if (bmap(inode, &b0) || !b0)
			return -EINVAL;		/* a hole, or no bmap */
		for (j = 1; j < per; j++) {
			b = (sector_t)p * per + j;
			if (bmap(inode, &b) || b != b0 + j)
				return -EINVAL;
		}
		sec = b0 << (bits - SECTOR_SHIFT);
		r = sw.nruns ? &sw.runs[sw.nruns - 1] : NULL;
		if (r && r->page + r->pages == p &&
		    r->sector + ((sector_t)r->pages << (PAGE_SHIFT - SECTOR_SHIFT)) == sec) {
			r->pages++;
			continue;
		}
		if (sw.nruns == cap) {
			struct swrun *n = kvmalloc_array(cap * 2, sizeof(*n), GFP_KERNEL);

			if (!n)
				return -ENOMEM;
			memcpy(n, sw.runs, cap * sizeof(*n));
			kvfree(sw.runs);
			sw.runs = n;
			cap *= 2;
		}
		sw.runs[sw.nruns++] = (struct swrun){ .page = p, .pages = 1, .sector = sec };
	}
	return 0;
}

static void swap_stop(void)
{
	if (sw.file && S_ISREG(file_inode(sw.file)->i_mode)) {
		struct inode *inode = file_inode(sw.file);

		inode_lock(inode);
		inode->i_flags &= ~S_SWAPFILE;
		inode_unlock(inode);
	}
	if (sw.bdev_file)
		fput(sw.bdev_file);
	if (sw.file)
		fput(sw.file);
	kvfree(sw.runs);
	kvfree(sw.map);
	if (sw.bounce)
		free_pages_exact(sw.bounce, sw.bounce_pages << PAGE_SHIFT);
	sw.bounce = NULL;
	sw.bounce_pages = 0;
	sw.file = sw.bdev_file = NULL;
	WRITE_ONCE(sw.bdev, NULL);
	sw.runs = NULL;
	sw.map = NULL;
	sw.nruns = 0;
	sw.nslots = sw.used = sw.hint = 0;
	sw.name[0] = 0;
}

/* swap_lock held */
static int swap_start(const char *name)
{
	union swap_header *h = NULL;
	struct inode *inode;
	unsigned long pages, last, n;
	loff_t pos = 0;
	int err;

	sw.file = filp_open(name, O_RDWR | O_LARGEFILE, 0);
	if (IS_ERR(sw.file)) {
		err = PTR_ERR(sw.file);
		sw.file = NULL;
		return err;
	}
	inode = file_inode(sw.file);
	if (S_ISBLK(inode->i_mode)) {
		sw.bdev_file = bdev_file_open_by_dev(inode->i_rdev,
						     BLK_OPEN_READ | BLK_OPEN_WRITE | BLK_OPEN_EXCL,
						     &sw, NULL);
		if (IS_ERR(sw.bdev_file)) {
			err = PTR_ERR(sw.bdev_file);
			sw.bdev_file = NULL;
			goto fail;
		}
		pages = bdev_nr_bytes(file_bdev(sw.bdev_file)) >> PAGE_SHIFT;
	} else if (S_ISREG(inode->i_mode) && inode->i_sb->s_bdev) {
		if (IS_SWAPFILE(inode)) {
			/* Do not call swap_stop(), which would clear S_SWAPFILE
			 * on an inode we did not mark. */
			fput(sw.file);
			sw.file = NULL;
			return -ETXTBSY;
		}
		pages = i_size_read(inode) >> PAGE_SHIFT;
	} else {
		err = -EINVAL;
		goto fail;
	}
	err = -ENOMEM;
	h = kmalloc(PAGE_SIZE, GFP_KERNEL);
	if (!h)
		goto fail;
	err = kernel_read(sw.file, h, PAGE_SIZE, &pos);
	if (err != PAGE_SIZE) {
		err = err < 0 ? err : -EINVAL;
		goto fail;
	}
	err = -EINVAL;
	if (memcmp(h->magic.magic, "SWAPSPACE2", 10) || h->info.version != 1) {
		pr_warn("rp2350-atrans-swap: %s has no swap signature (mkswap it)\n", name);
		goto fail;
	}
	last = min_t(unsigned long, h->info.last_page, pages - 1);
	if (last < 16)
		goto fail;
	if (S_ISREG(inode->i_mode)) {
		err = map_file(inode, last + 1);
		if (err) {
			pr_warn("rp2350-atrans-swap: %s: can't map its blocks (holes, or no bmap)\n", name);
			goto fail;
		}
		sw.bdev = inode->i_sb->s_bdev;
		inode_lock(inode);
		inode->i_flags |= S_SWAPFILE;	/* no writes or truncation meanwhile */
		inode_unlock(inode);
	} else {
		sw.bdev = file_bdev(sw.bdev_file);
	}
	sw.nslots = last;			/* pages 1..last */
	sw.map = kvcalloc(BITS_TO_LONGS(sw.nslots), sizeof(long), GFP_KERNEL);
	err = -ENOMEM;
	if (!sw.map)
		goto fail;
	/* bounce pages for the high pool's blocks: SW_BOUNCE, or fewer */
	if (atrans_pool_high_size()) {
		for (n = SW_BOUNCE; n; n /= 2) {
			sw.bounce = alloc_pages_exact(n << PAGE_SHIFT, GFP_KERNEL | __GFP_NOWARN);
			if (sw.bounce)
				break;
		}
		if (!sw.bounce)
			goto fail;
		sw.bounce_pages = n;
	}
	strscpy(sw.name, name, sizeof(sw.name));
	kfree(h);
	pr_info("rp2350-atrans-swap: %s, %lu KiB%s\n", name, sw.nslots << (PAGE_SHIFT - 10),
		sw.runs ? " (file)" : "");
	return 0;
fail:
	kfree(h);
	swap_stop();
	return err;
}

/*
 * "mkswap PATH": write a Linux swap signature, as mkswap does (Buildroot
 * leaves mkswap out of busybox on nommu): page 0 holds version 1,
 * last_page and "SWAPSPACE2" at its end. Not while it is the swap area.
 */
static int swap_mkswap(const char *name)
{
	union swap_header *h;
	struct file *f;
	struct inode *inode;
	unsigned long pages;
	loff_t pos = 0;
	ssize_t n;
	int err;

	if (sw.bdev && !strcmp(name, sw.name))
		return -EBUSY;
	f = filp_open(name, O_RDWR | O_LARGEFILE, 0);
	if (IS_ERR(f))
		return PTR_ERR(f);
	inode = file_inode(f);
	err = -EINVAL;
	if (S_ISBLK(inode->i_mode))
		pages = bdev_nr_bytes(I_BDEV(f->f_mapping->host)) >> PAGE_SHIFT;
	else if (S_ISREG(inode->i_mode))
		pages = i_size_read(inode) >> PAGE_SHIFT;
	else
		goto out;
	if (pages < 18)
		goto out;
	err = -ENOMEM;
	h = kzalloc(PAGE_SIZE, GFP_KERNEL);
	if (!h)
		goto out;
	h->info.version = 1;
	h->info.last_page = pages - 1;
	memcpy(h->magic.magic, "SWAPSPACE2", 10);
	n = kernel_write(f, h, PAGE_SIZE, &pos);
	kfree(h);
	err = n == PAGE_SIZE ? vfs_fsync(f, 0) : (n < 0 ? n : -EIO);
	if (!err)
		pr_info("rp2350-atrans-swap: mkswap %s, %lu KiB\n", name,
			(pages - 1) << (PAGE_SHIFT - 10));
out:
	fput(f);
	return err;
}

/* "out PID": swap that process out now, if it is idle (swap_lock held) */
static int swap_out_pid(const char *arg)
{
	struct task_struct *p;
	struct mm_struct *mm = NULL;
	unsigned long pid;
	int err;

	err = kstrtoul(arg, 10, &pid);
	if (err)
		return err;
	rcu_read_lock();
	p = find_task_by_vpid(pid);
	if (p) {
		task_lock(p);
		if (p->mm && p->mm->context.atrans && mmget_not_zero(p->mm))
			mm = p->mm;
		task_unlock(p);
	}
	rcu_read_unlock();
	if (!mm)
		return -ESRCH;
	err = mm == current->mm ? -EBUSY : swap_out(mm);	/* -EBUSY: not idle */
	mmput(mm);
	return err;
}

/*
 * "off": swap every swapped-out process back in, then stop. If some don't
 * fit back in memory, swap stays on and this fails with EBUSY (they are
 * still safe in swap). "off force", or "off" once the device is gone (the
 * card was pulled: its capacity is 0), kills those instead, with a log line
 * each. A process whose data can't be read back is killed either way. None
 * is ever left running on garbage. swap_lock held.
 */
static int swap_off(bool force)
{
	const char *why = NULL;
	int left;

	if (!get_capacity(sw.bdev->bd_disk))
		why = "swapoff with the device gone, and no room for it";	/* card pulled */
	else if (force)
		why = "swapoff force, and no room for it";
	WRITE_ONCE(draining, true);	/* no swap-outs meanwhile */
	left = swap_drain(why);
	WRITE_ONCE(draining, false);
	if (left) {
		pr_warn("rp2350-atrans-swap: swapoff refused: %d swapped-out processes don't fit back in memory (\"off force\" kills them)\n",
			left);
		return -EBUSY;
	}
	keep_drop(NULL);		/* every process is resident now */
	if (sw.used)
		pr_warn("rp2350-atrans-swap: swapoff: %lu slots still marked used\n", sw.used);
	pr_info("rp2350-atrans-swap: %s off\n", sw.name);
	swap_stop();
	return 0;
}

static ssize_t swap_write(struct file *f, const char __user *ubuf, size_t len, loff_t *ppos)
{
	char buf[80], *s;
	unsigned long v;
	ssize_t err;
	bool took;

	if (!capable(CAP_SYS_ADMIN))
		return -EPERM;
	if (len >= sizeof(buf))
		return -EINVAL;
	if (copy_from_user(buf, ubuf, len))
		return -EFAULT;
	buf[len] = 0;
	s = strim(buf);

	if (!strncmp(s, "verify ", 7)) {
		sw_verify = s[7] == '1';
		return len;
	}
	if (!strncmp(s, "z ", 2)) {
		err = kstrtoul(s + 2, 0, &v);
		if (!err) {
			took = swap_get();
			err = z_set(v);
			swap_put(took);
		}
		return err ?: len;
	}
	if (!strncmp(s, "low ", 4) || !strncmp(s, "age ", 4)) {
		err = kstrtoul(s + 4, 0, &v);
		if (err)
			return err;
		if (s[0] == 'a') {
			low_age = v;
		} else {
			low_kb = v;
			if (v)
				mod_delayed_work(system_wq, &low_work, HZ);
		}
		return len;
	}
	took = swap_get();
	if (!strncmp(s, "out ", 4)) {
		err = swap_on() && !READ_ONCE(draining) ? swap_out_pid(s + 4) : -EINVAL;
	} else if (!strcmp(s, "off") || !strcmp(s, "off force")) {
		err = READ_ONCE(draining) ? -EBUSY : (sw.bdev ? swap_off(s[3] == ' ') : 0);
	} else if (s[0] == '/') {
		err = (READ_ONCE(draining) || sw.bdev) ? -EBUSY : swap_start(s);
	} else if (!strncmp(s, "mkswap /", 8)) {
		err = READ_ONCE(draining) ? -EBUSY : swap_mkswap(s + 7);
	} else {
		err = -EINVAL;
	}
	swap_put(took);
	return err ?: len;
}

static unsigned long kb_per_s(unsigned long pages, u64 ns)
{
	return ns ? div64_u64((u64)pages * (PAGE_SIZE / 1024) * NSEC_PER_SEC, ns) : 0;
}

static int swap_show(struct seq_file *m, void *v)
{
	struct task_struct *p;
	struct mm_struct *mm;
	bool took;

	took = swap_get();
	if (sw.bdev)
		seq_printf(m, "swap %s (%s), %lu KiB, %lu KiB used\n", sw.name,
			   sw.runs ? "file" : "block device", sw.nslots << (PAGE_SHIFT - 10),
			   sw.used << (PAGE_SHIFT - 10));
	else
		seq_puts(m, "swap off\n");
	seq_printf(m, "compressed: %s, %lu of %lu KiB; %lu out, %lu KiB, %llu ms; %lu in, %lu KiB, %llu ms; %lu zero pages, %lu stored as they were; %lu didn't compress enough, %lu over the budget (%lu of them estimated; %llu ms), %lu not tried again; %lu no memory; images moved %lu\n",
		   zs.max ? "on" : "off", zs.used >> 10, zs.max >> 10, zs.outs,
		   zs.out_pages << (PAGE_SHIFT - 10), div_u64(zs.out_ns, NSEC_PER_MSEC), zs.ins,
		   zs.in_pages << (PAGE_SHIFT - 10), div_u64(zs.in_ns, NSEC_PER_MSEC), zs.zero,
		   zs.raw, zs.toobig, zs.full, zs.guessed, div_u64(zs.fail_ns, NSEC_PER_MSEC), zs.skip, zs.nomem,
		   zs.moves);
	seq_printf(m, "low %lu KiB (age %u s), free %lu KiB\n", low_kb, low_age,
		   global_zone_page_state(NR_FREE_PAGES) << (PAGE_SHIFT - 10));
	seq_printf(m, "swap-outs %lu, %lu KiB written, %llu ms, max %llu ms, %lu KiB/s; %lu KiB unchanged (not written), %lu KiB of zeros (no slot), hashing %llu ms; kept copies dropped %lu times\n",
		   st.outs, st.out_pages << (PAGE_SHIFT - 10), div_u64(st.out_ns, NSEC_PER_MSEC),
		   div_u64(st.out_max, NSEC_PER_MSEC), kb_per_s(st.out_pages, st.out_ns),
		   st.out_kept << (PAGE_SHIFT - 10), st.out_zero << (PAGE_SHIFT - 10),
		   div_u64(st.hash_ns, NSEC_PER_MSEC), st.keep_drops);
	seq_printf(m, "swap-ins %lu, %lu KiB (%lu KiB of them zeros, not read), %llu ms, max %llu ms, %lu KiB/s read\n",
		   st.ins, st.in_pages << (PAGE_SHIFT - 10), st.in_zero << (PAGE_SHIFT - 10),
		   div_u64(st.in_ns, NSEC_PER_MSEC), div_u64(st.in_max, NSEC_PER_MSEC),
		   kb_per_s(st.in_pages - st.in_zero, st.in_ns));
	seq_printf(m, "targeted %lu, cancelled %lu, background %lu, for the kernel %lu, no victim %lu, no space %lu, io errors %lu, swap-in waits %lu, killed %lu, swapped in by swapoff %lu, swap reads for /proc %lu, window reloads %lu, lock waits for the kernel %lu (%lu timed out), odd layouts %lu, skipped as just cancelled %lu, others chosen over ones waking soon %lu\n",
		   st.targeted, st.cancels, st.background, st.lend, st.nomem, st.nospace, st.ioerr,
		   st.retries, st.killed, st.drained, st.remote, st.reloads, st.lend_waits,
		   st.lend_timeouts, st.odd, st.recancel, st.soon);
	seq_puts(m, "  pid comm             KiB  block KiB  swapped for\n");
	rcu_read_lock();
	for_each_process(p) {
		struct rp2350_atrans_swap *s;

		task_lock(p);
		mm = p->mm;
		s = mm && mm->context.atrans ? mm->context.atrans->swap : NULL;
		if (s && s->state == SW_SWAPPED)
			seq_printf(m, "%5d %-16s %5lu  %5lu      %lu s%s\n", task_pid_nr(p), p->comm,
				   s->pages << (PAGE_SHIFT - 10), s->size >> 10,
				   (jiffies - s->when) / HZ, s->zkva ? " (compressed)" : "");
		task_unlock(p);
	}
	rcu_read_unlock();
	swap_put(took);
	return 0;
}

static int swap_open(struct inode *inode, struct file *file)
{
	return single_open(file, swap_show, NULL);
}

static const struct proc_ops swap_proc_ops = {
	.proc_open = swap_open,
	.proc_read = seq_read,
	.proc_lseek = seq_lseek,
	.proc_release = single_release,
	.proc_write = swap_write,
};

/* ---- what the rest of the kernel reports ------------------------------------------- */

/*
 * si_swapinfo() (include/linux/swap.h, patched by apply.sh): SwapTotal and
 * SwapFree in /proc/meminfo, sysinfo()'s totalswap and freeswap. Without
 * CONFIG_SWAP there is no other swap, and total_swap_pages stays 0, so
 * reclaim never tries to swap LRU pages. Read without swap_lock, which is
 * held across card I/O: the figures are a moment old at worst.
 */
void rp2350_atrans_si_swapinfo(struct sysinfo *val)
{
	unsigned long n = 0, used = 0;

	if (READ_ONCE(sw.bdev)) {
		n = READ_ONCE(sw.nslots);
		used = min(READ_ONCE(sw.used), n);
	}
	val->totalswap = n;
	val->freeswap = n - used;
}

/* /proc/swaps, as mm/swapfile.c prints it (it needs CONFIG_SWAP) */
static int swaps_show(struct seq_file *m, void *v)
{
	unsigned long kb, used;
	bool took;
	int len;

	seq_puts(m, "Filename\t\t\t\tType\t\tSize\t\tUsed\t\tPriority\n");
	took = swap_get();
	if (sw.bdev && sw.file) {
		kb = sw.nslots << (PAGE_SHIFT - 10);
		used = sw.used << (PAGE_SHIFT - 10);
		len = seq_file_path(m, sw.file, " \t\n\\");
		seq_printf(m, "%*s%s\t%lu\t%s%lu\t%s%d\n", len < 40 ? 40 - len : 1, " ",
			   sw.runs ? "file\t" : "partition", kb, kb < 10000000 ? "\t" : "",
			   used, used < 10000000 ? "\t" : "", -2);
	}
	swap_put(took);
	return 0;
}

static int __init rp2350_atrans_swap_init(void)
{
	void *z = (void *)get_zeroed_page(GFP_KERNEL);

	if (!z)
		return -ENOMEM;
	zero_hash = xxh64(z, PAGE_SIZE, 0);
	free_page((unsigned long)z);
	proc_create("atrans-swap", 0644, NULL, &swap_proc_ops);
	proc_create_single("swaps", 0444, NULL, swaps_show);
	return 0;
}
device_initcall(rp2350_atrans_swap_init);
