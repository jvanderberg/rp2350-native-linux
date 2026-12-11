// SPDX-License-Identifier: GPL-2.0
/*
 * The ATRANS pool: a physically contiguous piece of PSRAM taken at boot
 * (atrans_pool= on the command line, default 5 MiB, 0: none) from which
 * rp2350-atrans.c's block_alloc() takes ATRANS blocks (data and shared
 * text) first. Kernel and FDPIC allocations never land in it, so every
 * page of the pool is either free or part of an ATRANS block.
 *
 * And ATRANS blocks can move: a process sees only its windows, so a block
 * that isn't in use can be copied elsewhere and the window repointed at the
 * next switch (atrans_block_move() in rp2350-atrans.c). When no gap in the
 * pool fits a request but the pool has enough free space, the pool is
 * compacted: in the stretch between unmovable blocks that needs the least
 * copying, the movable blocks slide down to close the gaps, which leaves
 * one free run at its top. Unmovable: the current process's block and
 * text (the caller may be using them), except when it allows compaction
 * (growth, fork, exec, swap-in/swapoff, or pool shrink; then its windows
 * are repointed at once), a block whose mmap lock is
 * held (growth, fork, swap-out, /proc readers), and a block not yet owned
 * (being filled: exec, fork, swap-in). Nothing here sleeps while blocks move, and
 * the kernel is uniprocessor and not preemptible, so no task runs in a
 * block while it moves.
 *
 * The pool is elastic. Its end moves: free space at its top is lent to the
 * page allocator when the kernel side runs short (a shrinker, and
 * rp2350_alloc_exact() for FDPIC memory), and the pool grows back into the
 * free pages past its end when an ATRANS block needs the room. It never
 * shrinks below atrans_pool_min= (default 2 MiB). Kernel memory is not
 * movable and FDPIC programs are not swappable, so the kernel side comes
 * first: ATRANS blocks can be swapped out, a failed kernel allocation runs
 * the OOM killer.
 *
 * When the pool can't satisfy a request, block_alloc() falls back to the
 * page allocator (then cache drops, then swap).
 *
 * The high pool: PSRAM past the kernel's RAM. The kernel's RAM is at most
 * 8 MiB (ATRANS5/6; ATRANS4 and ATRANS7 are the process windows), so on a
 * 16 MiB chip the boot stub reports the rest in /chosen/rp2350,psram-high
 * (device offset, size), and all of it is a second pool, fixed in size:
 * nothing else can use it, so it neither lends nor grows. Its blocks have
 * no kernel address. Their "kva" is CONFIG_DRAM_BASE + device offset, as
 * for any block, so ATRANS4/7 map them and notrans() reaches them the same
 * way, but it is never dereferenced: at or past high_memory
 * (block_direct()), the text loader and swap I/O go through bounce pages.
 * Blocks go to the high pool first, keeping the kernel's RAM for the
 * kernel; each pool is compacted on its own.
 *
 * Bookkeeping: one extent per block, in a list sorted by address, per pool,
 * under pool_mutex. Free space is what lies between extents.
 */
#include <linux/init.h>
#include <linux/ktime.h>
#include <linux/math64.h>
#include <linux/memblock.h>
#include <linux/list.h>
#include <linux/mm.h>
#include <linux/mutex.h>
#include <linux/seq_file.h>
#include <linux/shrinker.h>
#include <linux/slab.h>
#include <linux/string.h>
#include <linux/swap.h>
#include <linux/vmstat.h>
#include <linux/workqueue.h>
#include <linux/mmzone.h>
#include <linux/of.h>
#include <asm/rp2350-atrans.h>
#include "rp2350-atrans-internal.h"

struct pool_ext {
	struct list_head list;
	unsigned long kva, size;
	struct mm_struct *mm;		/* a process's data block, or */
	struct atrans_text *text;	/* a shared text block; neither: being filled */
};

struct pool {
	unsigned long base, end;	/* kva; end == base: no pool */
	unsigned long hi;		/* the furthest end may grow (end of RAM; high pool: end) */
	unsigned long used;		/* bytes in extents */
	struct list_head exts;
	const char *name;
};

static struct pool lo = { .exts = LIST_HEAD_INIT(lo.exts), .name = "pool" };
static struct pool hi = { .exts = LIST_HEAD_INIT(hi.exts), .name = "high pool" };
static unsigned long pool_req = 5UL << 20, pool_min = 2UL << 20;
static bool pool_high = true;
static DEFINE_MUTEX(pool_mutex);
static struct {
	unsigned long allocs, fails, compactions, moves, moved_bytes, move_us_max;
	unsigned long lent, lends, grown, grows;	/* bytes and times */
	unsigned long lent_scan;			/* bytes, by the shrinker */
} pst;

static int __init atrans_pool_param(char *s)
{
	pool_req = PAGE_ALIGN(memparse(s, NULL));
	return 0;
}
early_param("atrans_pool", atrans_pool_param);

static int __init atrans_pool_min_param(char *s)
{
	pool_min = PAGE_ALIGN(memparse(s, NULL));
	return 0;
}
early_param("atrans_pool_min", atrans_pool_min_param);

/* atrans_pool_high=0: leave PSRAM past the kernel's RAM unused */
static int __init atrans_pool_high_param(char *s)
{
	pool_high = memparse(s, NULL) != 0;
	return 0;
}
early_param("atrans_pool_high", atrans_pool_high_param);

static bool in_pool(struct pool *p, unsigned long kva)
{
	return kva >= p->base && kva < p->end;
}

static struct pool *pool_of(unsigned long kva)
{
	return in_pool(&hi, kva) ? &hi : in_pool(&lo, kva) ? &lo : NULL;
}

bool atrans_pool_has(unsigned long kva)
{
	return pool_of(kva);
}

static struct pool_ext *ext_find(struct pool *p, unsigned long kva)
{
	struct pool_ext *e;

	list_for_each_entry(e, &p->exts, list)
		if (e->kva == kva)
			return e;
	return NULL;
}

/* end of the free space after e (NULL: from the pool's start) */
static unsigned long gap_end(struct pool *p, struct pool_ext *e)
{
	struct list_head *n = e ? e->list.next : p->exts.next;

	return n == &p->exts ? p->end : list_entry(n, struct pool_ext, list)->kva;
}

/* best fit: the smallest gap that holds size; 0 if none. *after: the
 * extent the gap follows (NULL: the pool's start). */
static unsigned long fit(struct pool *p, unsigned long size, struct pool_ext **after)
{
	unsigned long best = 0, bestlen = ULONG_MAX, s, len;
	struct pool_ext *e, *prev = NULL;

	s = p->base;
	list_for_each_entry(e, &p->exts, list) {
		len = e->kva - s;
		if (len >= size && len < bestlen) {
			best = s;
			bestlen = len;
			*after = prev;
		}
		s = e->kva + e->size;
		prev = e;
	}
	len = p->end - s;
	if (len >= size && len < bestlen) {
		best = s;
		*after = prev;
	}
	return best;
}

static bool movable(struct pool_ext *e)
{
	return atrans_may_move(e->mm, e->text);
}

static bool move_ext(struct pool_ext *e, unsigned long dst)
{
	if (!atrans_block_move(e->mm, e->text, e->kva, dst, e->size))
		return false;
	pst.moves++;
	pst.moved_bytes += e->size;
	e->kva = dst;
	return true;
}

static void time_moves(u64 t0)
{
	t0 = div_u64(ktime_get_ns() - t0, 1000);
	pst.move_us_max = max_t(unsigned long, pst.move_us_max, t0);
}

/* Slide the extents from `first` that start below `end` down to dst, closing
 * the gaps between them. One that can't move stays, and the slide goes on
 * after it. */
static void slide_down(struct pool *p, struct pool_ext *first, unsigned long dst, unsigned long end)
{
	struct pool_ext *e;
	u64 t0 = ktime_get_ns();

	pst.compactions++;
	for (e = first; !list_entry_is_head(e, &p->exts, list) && e->kva < end;
	     e = list_next_entry(e, list)) {
		if (e->kva != dst && !move_ext(e, dst))
			dst = e->kva;
		dst += e->size;
	}
	time_moves(t0);
}

static void compact_top(struct pool *p);

/*
 * Testing (offset processes, docs/offset-processes.md): move every movable
 * process block of the pool in the kernel's RAM to another free gap that
 * holds it, the best fit, so that processes are moved while they run.
 * Returns how many moved.
 */
/* the top of the highest gap a block of size fits in */
static unsigned long fit_high(struct pool *p, unsigned long size, struct pool_ext **after)
{
	unsigned long best = 0, s = p->base, d;
	struct pool_ext *x, *prev = NULL;

	list_for_each_entry(x, &p->exts, list) {
		if (x->kva - s >= size) {
			d = (x->kva - size) & PAGE_MASK;
			if (d >= s) {
				best = d;
				*after = prev;
			}
		}
		s = x->kva + x->size;
		prev = x;
	}
	if (p->end - s >= size) {
		d = (p->end - size) & PAGE_MASK;
		if (d >= s) {
			best = d;
			*after = prev;
		}
	}
	return best;
}

/* test hook (the shake parameter): move every process block, to the
 * lowest gap it fits (high false) or the highest */
int atrans_pool_shake(bool high)
{
	struct pool *p = &lo;
	struct pool_ext *e, *n, *after;
	unsigned long dst;
	int moved = 0;
	LIST_HEAD(done);

	mutex_lock(&pool_mutex);
	list_for_each_entry_safe_reverse(e, n, &p->exts, list) {
		if (!e->mm || !movable(e))
			continue;
		after = NULL;
		dst = high ? fit_high(p, e->size, &after) : fit(p, e->size, &after);
		if (!dst || (!high && after == e))
			continue;
		if (!move_ext(e, dst))
			continue;
		/* keep the list sorted by address */
		if (after != e)
			list_move(&e->list, after ? &after->list : &p->exts);
		moved++;
	}
	mutex_unlock(&pool_mutex);
	return moved;
}

/* where the free space at the pool's top starts */
static unsigned long top_start(struct pool *p)
{
	struct pool_ext *e;

	if (list_empty(&p->exts))
		return p->base;
	e = list_last_entry(&p->exts, struct pool_ext, list);
	return e->kva + e->size;
}

/* No cache line under the kernel address of pool memory, so that blocks
 * from the pool need no flush (block_alloc): the kernel may have left dirty
 * ones on pages the pool takes. */
static void pool_clean(void)
{
	unsigned long flags;

	local_irq_save(flags);
	xip_flush_all();
	local_irq_restore(flags);
}

/* Grow the pool's end by up to `want` bytes into free pages past it (the
 * pool in the kernel's RAM only: the high pool's end is its limit). */
static unsigned long pool_grow(struct pool *p, unsigned long want)
{
	unsigned long got;

	want = min(PAGE_ALIGN(want), p->hi - p->end);
	got = atrans_run_take_at(p->end, want);
	if (got) {
		pool_clean();		/* the page allocator's lines under them */
		p->end += got;
		pst.grown += got;
		pst.grows++;
	}
	return got;
}

/* Lend up to `pages` pages of free space at the pool's top to the page
 * allocator, compacting first if the top lacks them; pool_mutex held. */
static unsigned long pool_lend_locked(unsigned long pages)
{
	unsigned long want = pages << PAGE_SHIFT, top, rel, flags;
	unsigned int prev;

	if (!want || lo.end - lo.base <= pool_min)
		return 0;
	want = min(want, lo.end - lo.base - pool_min);
	if (lo.end - top_start(&lo) < want && lo.end - lo.base - lo.used > lo.end - top_start(&lo)) {
		prev = atrans_alloc_begin(false);
		compact_top(&lo);
		atrans_alloc_end(prev);
	}
	top = max(top_start(&lo), lo.base + pool_min);
	if (top >= lo.end)
		return 0;
	rel = min(want, lo.end - top);
	local_irq_save(flags);
	xip_flush_all();		/* no line of the pool's may land in them later */
	local_irq_restore(flags);
	lo.end -= rel;
	free_pages_exact((void *)lo.end, rel);
	pst.lent += rel;
	pst.lends++;
	return rel >> PAGE_SHIFT;
}

/* Read without pool_mutex (/proc/meminfo, sysinfo): every update keeps
 * used within the pool, and a stale value is only a moment old. */
static unsigned long free_bytes(struct pool *p)
{
	unsigned long size = READ_ONCE(p->end) - p->base, used = READ_ONCE(p->used);

	return size > used ? size - used : 0;
}

/* both pools */
unsigned long atrans_pool_free_bytes(void)
{
	return free_bytes(&lo) + free_bytes(&hi);
}

unsigned long atrans_pool_size(void)
{
	return READ_ONCE(lo.end) - lo.base + hi.end - hi.base;
}

/* the high pool: memory the page allocator doesn't know of */
unsigned long atrans_pool_high_size(void)
{
	return hi.end - hi.base;
}

/* rp2350_alloc_exact(): FDPIC memory found no run */
unsigned long atrans_pool_lend(unsigned long pages)
{
	unsigned long n;

	if (lo.end == lo.base)
		return 0;
	mutex_lock(&pool_mutex);
	n = pool_lend_locked(pages);
	mutex_unlock(&pool_mutex);
	return n;
}

/*
 * The shrinker: when an allocation is waiting (direct reclaim), lend the
 * pool's free space, but only once the page cache is mostly gone. Space
 * lent comes back only if nothing unmovable lands next to it, so the cache
 * goes first, and kswapd (keeping its watermarks, nobody waiting) lends
 * nothing: lending idle sessions' room to it would leave the pool at its
 * minimum and the free pages scattered, where no ATRANS block fits.
 */
#define POOL_CACHE_LOW	(256UL << 10)

/* reclaimable page cache: the file LRUs. Not NR_FILE_PAGES, which counts
 * ramfs (tmpfs here) pages too: they sit on the unevictable list, so a few
 * hundred KiB in /tmp and /run would keep the cache "not low", and nothing
 * would be lent with free pages at the min watermark and megabytes free in
 * the pool. Nor their dirty pages and those under writeback: reclaim can't
 * take them until the device has them. Writing to the SD card faster than
 * it takes the data (dd from /dev/zero) kept ~440 KiB of the LRUs waiting
 * on it, the cache "not low", and the writer was OOM-killed with 2 MiB free
 * in the pool. */
static unsigned long file_lru_pages(void)
{
	long n = global_node_page_state(NR_ACTIVE_FILE) +
		 global_node_page_state(NR_INACTIVE_FILE) -
		 global_node_page_state(NR_FILE_DIRTY) -
		 global_node_page_state(NR_WRITEBACK);

	return n > 0 ? n : 0;
}

static unsigned long pool_lendable(void)
{
	unsigned long file, freeb;

	if (lo.end - lo.base <= pool_min)
		return 0;
	file = file_lru_pages();
	if ((file << PAGE_SHIFT) > POOL_CACHE_LOW)
		return 0;
	freeb = lo.end - lo.base - lo.used;
	return min(freeb, lo.end - lo.base - pool_min) >> PAGE_SHIFT;
}

/* free pages below the high watermark: the kernel side is really short,
 * not just missing a run (lending for a missing run goes on in batches
 * until the pool hits its minimum, megabytes at boot) */
static bool pages_short(void)
{
	unsigned long high = 0;
	struct zone *z;

	for_each_populated_zone(z)
		high += high_wmark_pages(z);
	return global_zone_page_state(NR_FREE_PAGES) < high;
}

/* page cache mostly gone: the kernel side's need is real */
static bool cache_low(void)
{
	return (file_lru_pages() << PAGE_SHIFT) <= POOL_CACHE_LOW;
}

static unsigned long pool_count(struct shrinker *sh, struct shrink_control *sc)
{
	unsigned long n;

	if ((current->flags & PF_KSWAPD) || !pages_short())
		return 0;
	n = pool_lendable();

	/* nothing free to lend: swapping an idle process out makes some (or
	 * frees its pages, for a block outside the pool) */
	if (!n && cache_low())
		n = 32;
	return n;
}

/* the shrinker's lending: the pool may be busy (a move, a growth) */
static unsigned long pool_scan_lend(unsigned long nr)
{
	unsigned long n = 0;

	nr = min(nr, pool_lendable());
	if (nr && mutex_trylock(&pool_mutex)) {
		n = pool_lend_locked(nr);
		pst.lent_scan += n << PAGE_SHIFT;
		mutex_unlock(&pool_mutex);
	}
	return n;
}

static unsigned long pool_scan(struct shrinker *sh, struct shrink_control *sc)
{
	unsigned long n, freed = 0, f0;
	long d;

	/* not for an allocation that may fail (opportunistic, or one with a
	 * fallback of its own: block_alloc, rp2350_alloc_exact) */
	if (sc->gfp_mask & __GFP_NORETRY)
		return SHRINK_STOP;
	if ((current->flags & PF_KSWAPD) || !pages_short())
		return SHRINK_STOP;
	n = pool_scan_lend(sc->nr_to_scan);
	/* nothing lent: no free space, or what there is can't be gathered at
	 * the top (a block that can't move: its mmap lock is taken), or the
	 * pool is busy. Swap out the process asleep longest (the card: only
	 * where I/O may be started), then lend what that freed. Counting the
	 * pool's free space as reclaimed without lending it would leave a
	 * GFP_KERNEL allocation to the OOM killer with hundreds of KiB free in
	 * the pool behind one pinned block. */
	if (!n && cache_low() && (sc->gfp_mask & __GFP_IO) && (sc->gfp_mask & __GFP_FS)) {
		f0 = global_zone_page_state(NR_FREE_PAGES);
		if (rp2350_atrans_swap_out_idle()) {
			d = global_zone_page_state(NR_FREE_PAGES) - f0;
			freed = d > 0 ? d : 0;	/* a block outside the pool */
			n = pool_scan_lend(sc->nr_to_scan);
		}
	}
	n += freed;
	if (!n)
		return SHRINK_STOP;
	mm_account_reclaimed_pages(n);
	return n;
}

/*
 * Make a free run of size bytes. Stretches are the spans between unmovable
 * extents; sliding a stretch's movable extents down leaves all its free
 * space in one run at its top. Pick the stretch with room that needs the
 * fewest bytes copied, and slide it. Returns whether it made the run (a
 * block can still refuse to move: its mmap lock is taken).
 */
static bool compact(struct pool *p, unsigned long size)
{
	struct pool_ext *e, *first, *best_first = NULL;
	unsigned long s, used, cost, best_cost = ULONG_MAX, dst, end, best_end = 0;

	/* scan stretches: [s, end), extents from `first` up to the next unmovable one */
	s = p->base;
	first = list_first_entry(&p->exts, struct pool_ext, list);	/* the head if empty */
	e = first;
	used = cost = 0;
	dst = s;
	for (;;) {
		bool at_end = list_entry_is_head(e, &p->exts, list);

		if (at_end || !movable(e)) {
			end = at_end ? p->end : e->kva;
			if (end - s - used >= size && cost < best_cost) {
				best_cost = cost;
				best_first = first;
				best_end = end;
				dst = s;
			}
			if (at_end)
				break;
			s = e->kva + e->size;
			first = list_next_entry(e, list);
			used = cost = 0;
			e = first;
			continue;
		}
		/* where it lands when its stretch slides down: copied if it moves */
		if (e->kva != s + used)
			cost += e->size;
		used += e->size;
		e = list_next_entry(e, list);
	}
	if (!best_cost || best_cost == ULONG_MAX)
		return false;		/* no stretch can do it, or nothing to move */
	slide_down(p, best_first, dst, best_end);
	return true;
}

/* Slide the movable extents of the last stretch (after the last unmovable
 * extent) down: all its free space ends up at the pool's top. */
static void compact_top(struct pool *p)
{
	struct pool_ext *e, *first = list_first_entry(&p->exts, struct pool_ext, list);
	unsigned long dst = p->base;

	list_for_each_entry(e, &p->exts, list)
		if (!movable(e)) {
			dst = e->kva + e->size;
			first = list_next_entry(e, list);
		}
	if (!list_entry_is_head(first, &p->exts, list))
		slide_down(p, first, dst, p->end);
}

/* room for size bytes in p after growing it, then compacting, then growing
 * again (only the pool in the kernel's RAM grows); pool_mutex held */
static unsigned long pool_fit_hard(struct pool *p, unsigned long size, struct pool_ext **after)
{
	unsigned long kva = 0;

	if (p->end == p->base || size > p->hi - p->base)
		return 0;
	if (pool_grow(p, size - min(size, p->end - top_start(p))))
		kva = fit(p, size, after);
	if (!kva && compact(p, size))
		kva = fit(p, size, after);
	if (!kva && pool_grow(p, size - min(size, p->end - top_start(p))))
		kva = fit(p, size, after);
	return kva;
}

/*
 * A block of size bytes from a pool, owned by nobody yet; 0: none. A free
 * gap in the high pool, then in the pool in the kernel's RAM, then the high
 * pool compacted (copying blocks rather than taking the kernel's pages),
 * then the other pool grown and compacted.
 */
unsigned long atrans_pool_alloc(unsigned long size)
{
	struct pool_ext *e, *after = NULL;
	struct pool *p = &hi;
	unsigned long kva;

	if ((lo.end == lo.base || size > lo.hi - lo.base) &&
	    (hi.end == hi.base || size > hi.hi - hi.base))
		return 0;
	e = kzalloc(sizeof(*e), GFP_KERNEL);
	if (!e)
		return 0;
	mutex_lock(&pool_mutex);
	kva = hi.end != hi.base ? fit(&hi, size, &after) : 0;
	if (!kva && lo.end != lo.base) {
		p = &lo;
		kva = fit(&lo, size, &after);
	}
	if (!kva) {
		p = &hi;
		kva = pool_fit_hard(&hi, size, &after);
	}
	if (!kva) {
		p = &lo;
		kva = pool_fit_hard(&lo, size, &after);
	}
	if (!kva) {
		pst.fails++;
		mutex_unlock(&pool_mutex);
		kfree(e);
		return 0;
	}
	e->kva = kva;
	e->size = size;
	list_add(&e->list, after ? &after->list : &p->exts);
	p->used += size;
	pst.allocs++;
	mutex_unlock(&pool_mutex);
	return kva;
}

void atrans_pool_free(unsigned long kva)
{
	struct pool *p = pool_of(kva);
	struct pool_ext *e = NULL;

	mutex_lock(&pool_mutex);
	if (p)
		e = ext_find(p, kva);
	if (e) {
		list_del(&e->list);
		p->used -= e->size;
	}
	mutex_unlock(&pool_mutex);
	WARN_ON_ONCE(!e);
	kfree(e);
}

/*
 * Make room for e to grow to nsize in place. In e's stretch (between the
 * unmovable extents around it, or the pool's ends), slide the extents
 * before it, and e itself when it may move (a growing process allows it),
 * down, and those after it up: all the stretch's free space ends up right
 * after e. A process that grows keeps its block, so it needs no second one
 * to copy into: only the growth has to be free.
 */
static void make_room(struct pool *p, struct pool_ext *e, unsigned long nsize)
{
	struct pool_ext *x, *first = e, *last = e;
	unsigned long lo_ = e->kva, hi_ = p->end, used = 0, dst;
	u64 t0;

	if (movable(e)) {
		lo_ = p->base;
		for (x = list_prev_entry(e, list); !list_entry_is_head(x, &p->exts, list);
		     x = list_prev_entry(x, list)) {
			if (!movable(x)) {
				lo_ = x->kva + x->size;
				break;
			}
			used += x->size;
			first = x;
		}
	}
	for (x = list_next_entry(e, list); !list_entry_is_head(x, &p->exts, list);
	     x = list_next_entry(x, list)) {
		if (!movable(x)) {
			hi_ = x->kva;
			break;
		}
		used += x->size;
		last = x;
	}
	if (hi_ - lo_ < used + nsize)
		return;
	pst.compactions++;
	t0 = ktime_get_ns();
	dst = lo_;
	for (x = first; ; x = list_next_entry(x, list)) {
		if (x->kva != dst && !move_ext(x, dst))
			goto out;
		dst += x->size;
		if (x == e)
			break;
	}
	dst = hi_;
	for (x = last; x != e; x = list_prev_entry(x, list)) {
		dst -= x->size;
		if (x->kva != dst && !move_ext(x, dst))
			break;
		dst = x->kva;
	}
out:
	time_moves(t0);
}

/* grow the block at kva to nsize in place, if the space after it is free
 * (or can be made free) */
bool atrans_pool_extend(unsigned long kva, unsigned long nsize)
{
	struct pool *p = pool_of(kva);
	struct pool_ext *e = NULL;
	bool ok = false;

	mutex_lock(&pool_mutex);
	if (p)
		e = ext_find(p, kva);
	/* the last block: past the pool's end first (cheap), then moves */
	if (e && gap_end(p, e) - e->kva < nsize && list_is_last(&e->list, &p->exts))
		pool_grow(p, nsize - (gap_end(p, e) - e->kva));
	if (e && gap_end(p, e) - e->kva < nsize)
		make_room(p, e, nsize);
	if (e && gap_end(p, e) - e->kva < nsize && list_is_last(&e->list, &p->exts))
		pool_grow(p, nsize - (gap_end(p, e) - e->kva));
	if (e && gap_end(p, e) - e->kva >= nsize) {
		p->used += nsize - e->size;
		e->size = nsize;
		ok = true;
	} else if (e) {
		struct pool_ext *x;
		unsigned int unmov = 0;

		list_for_each_entry(x, &p->exts, list)
			unmov += x != e && !movable(x);
		pr_info_ratelimited("rp2350-atrans: %s: no room to extend %lu to %lu KiB: free %lu KiB, %u blocks unmovable%s\n",
				    p->name, e->size >> 10, nsize >> 10, (p->end - p->base - p->used) >> 10,
				    unmov, movable(e) ? "" : ", itself unmovable");
	}
	mutex_unlock(&pool_mutex);
	return ok;
}

void atrans_pool_trim(unsigned long kva, unsigned long nsize)
{
	struct pool *p = pool_of(kva);
	struct pool_ext *e = NULL;

	mutex_lock(&pool_mutex);
	if (p)
		e = ext_find(p, kva);
	if (e && nsize < e->size) {
		p->used -= e->size - nsize;
		e->size = nsize;
	}
	mutex_unlock(&pool_mutex);
}

/*
 * Move current's data block (mm is current->mm) out of the high pool into
 * the pool in the kernel's RAM, compacting or growing that pool for room if
 * it must; true if it is in the kernel's RAM now. For readers that reach
 * PSRAM only through the kernel's fixed windows (ATRANS5/6): the XIP stream
 * (rp2350-glass.c) translates every address it is given, the untranslated
 * alias's too, so a block in the high pool can't be streamed. The caller
 * holds no mmap lock (the move takes it for writing).
 */
bool atrans_pool_lower(struct mm_struct *mm)
{
	unsigned long src = mm->context.atrans_kva, dst = 0;
	struct pool_ext *e, *after = NULL;
	unsigned int prev;
	bool ok = false;

	if (!src || !in_pool(&hi, src))
		return block_direct(src);
	mutex_lock(&pool_mutex);
	e = ext_find(&hi, src);
	if (e && e->mm == mm && lo.end != lo.base) {
		dst = fit(&lo, e->size, &after);
		if (!dst)
			dst = pool_fit_hard(&lo, e->size, &after);
	}
	if (dst) {
		u64 t0 = ktime_get_ns();

		prev = atrans_alloc_begin(false);
		ok = atrans_block_move(mm, NULL, src, dst, e->size);
		atrans_alloc_end(prev);
		if (ok) {
			list_del(&e->list);
			hi.used -= e->size;
			e->kva = dst;
			list_add(&e->list, after ? &after->list : &lo.exts);
			lo.used += e->size;
			pst.moves++;
			pst.moved_bytes += e->size;
			time_moves(t0);
		}
	}
	mutex_unlock(&pool_mutex);
	return ok;
}

/* the block at kva now belongs to mm (data) or t (text): it may move */
/* Return once no move is under way (moves happen under pool_mutex). */
void atrans_pool_sync(void)
{
	mutex_lock(&pool_mutex);
	mutex_unlock(&pool_mutex);
}

void atrans_pool_own(unsigned long kva, struct mm_struct *mm, struct atrans_text *t)
{
	struct pool *p = pool_of(kva);
	struct pool_ext *e = NULL;

	mutex_lock(&pool_mutex);
	if (p)
		e = ext_find(p, kva);
	if (e) {
		e->mm = mm;
		e->text = t;
	}
	mutex_unlock(&pool_mutex);
}

/* For swap's targeted reclaim (rp2350-atrans-swap.c): mark the free pages
 * of the pool in the kernel's RAM in cls (one byte per page from start_pfn,
 * 1: free), as it marks free buddy pages. */
void atrans_pool_mark_free(u8 *cls, unsigned long start_pfn, unsigned long end_pfn)
{
	unsigned long s, pfn, e_pfn;
	struct pool_ext *e;

	if (lo.end == lo.base)
		return;
	mutex_lock(&pool_mutex);
	s = lo.base;
	list_for_each_entry(e, &lo.exts, list) {
		for (pfn = virt_to_pfn((void *)s), e_pfn = virt_to_pfn((void *)e->kva); pfn < e_pfn; pfn++)
			if (pfn >= start_pfn && pfn < end_pfn)
				cls[pfn - start_pfn] = 1;
		s = e->kva + e->size;
	}
	if (lo.end > s)
		for (pfn = virt_to_pfn((void *)s), e_pfn = virt_to_pfn((void *)lo.end); pfn < e_pfn; pfn++)
			if (pfn >= start_pfn && pfn < end_pfn)
				cls[pfn - start_pfn] = 1;
	mutex_unlock(&pool_mutex);
}

/* free pages in p in all; pool_mutex held */
static unsigned long free_pages_in(struct pool *p)
{
	unsigned long s = p->base, free = 0;
	struct pool_ext *e;

	list_for_each_entry(e, &p->exts, list) {
		free += e->kva - s;
		s = e->kva + e->size;
	}
	return (free + p->end - s) >> PAGE_SHIFT;
}

/* atrans_pool_pick() for one pool: blocks in it whose swap-out frees enough,
 * the smallest single one that does, else the largest first */
static unsigned long pick_in(struct pool *p, unsigned long pages, unsigned long free,
			     const unsigned long *kva, const unsigned long *npages,
			     unsigned int n, bool *pick)
{
	unsigned long need, got = 0, best;
	unsigned int i, b;

	if (p->end == p->base || pages > (p->end - p->base) >> PAGE_SHIFT)
		return ULONG_MAX;
	if (free >= pages)
		return 0;
	need = pages - free;
	for (i = 0, b = n; i < n; i++)
		if (in_pool(p, kva[i]) && npages[i] >= need && (b == n || npages[i] < npages[b]))
			b = i;
	if (b < n) {
		pick[b] = true;
		return npages[b];
	}
	while (got < need) {
		for (i = 0, b = n, best = 0; i < n; i++)
			if (!pick[i] && in_pool(p, kva[i]) && npages[i] > best) {
				best = npages[i];
				b = i;
			}
		if (b == n)
			break;
		pick[b] = true;
		got += best;
	}
	if (got >= need)
		return got;
	memset(pick, 0, n * sizeof(*pick));
	return ULONG_MAX;
}

/*
 * For swap's targeted reclaim: in a pool, compaction makes any free space
 * usable, so a run of `pages` needs only that much free in all. Of the n
 * swap-out candidates (block kva, npages pages), pick blocks in one pool
 * whose swap-out frees enough there, in the pool where that costs least
 * (pick_in). Sets pick[i]; returns the pages picked (0: a pool has the room
 * already), ULONG_MAX: no pool can make it.
 */
unsigned long atrans_pool_pick(unsigned long pages, const unsigned long *kva,
			       const unsigned long *npages, unsigned int n, bool *pick)
{
	unsigned long flo, fhi, clo, chi;
	bool ph[ATRANS_PICK_MAX];

	if (WARN_ON_ONCE(n > ATRANS_PICK_MAX))
		n = ATRANS_PICK_MAX;
	mutex_lock(&pool_mutex);
	flo = free_pages_in(&lo);
	fhi = free_pages_in(&hi);
	mutex_unlock(&pool_mutex);
	chi = pick_in(&hi, pages, fhi, kva, npages, n, pick);
	if (!chi)
		return 0;
	memcpy(ph, pick, n * sizeof(*pick));
	memset(pick, 0, n * sizeof(*pick));
	clo = pick_in(&lo, pages, flo, kva, npages, n, pick);
	if (chi < clo)
		memcpy(pick, ph, n * sizeof(*pick));
	return min(chi, clo);
}

/* for block_alloc's failure line: size, free, largest free, both pools
 * (0s if busy) */
void atrans_pool_diag(unsigned long *size, unsigned long *free, unsigned long *largest)
{
	struct pool *pools[] = { &lo, &hi }, *p;
	unsigned long s;
	struct pool_ext *e;
	int i;

	*size = *free = *largest = 0;
	if (!mutex_trylock(&pool_mutex))
		return;
	for (i = 0; i < ARRAY_SIZE(pools); i++) {
		p = pools[i];
		if (p->end == p->base)
			continue;
		s = p->base;
		list_for_each_entry(e, &p->exts, list) {
			*free += e->kva - s;
			*largest = max(*largest, e->kva - s);
			s = e->kva + e->size;
		}
		*free += p->end - s;
		*largest = max(*largest, p->end - s);
		*size += p->end - p->base;
	}
	mutex_unlock(&pool_mutex);
}

static void pool_show(struct seq_file *m, struct pool *p)
{
	unsigned long s, free = 0, largest = 0, n = 0;
	struct pool_ext *e;

	s = p->base;
	list_for_each_entry(e, &p->exts, list) {
		free += e->kva - s;
		largest = max(largest, e->kva - s);
		s = e->kva + e->size;
		n++;
	}
	free += p->end - s;
	largest = max(largest, p->end - s);
	seq_printf(m, "%s %08lx %lu KiB: %lu blocks, free %lu KiB, largest free %lu KiB\n",
		   p->name, p->base - CONFIG_DRAM_BASE, (p->end - p->base) >> 10, n, free >> 10,
		   largest >> 10);
	list_for_each_entry(e, &p->exts, list)
		seq_printf(m, "  %08lx %5lu KiB %s\n", e->kva - CONFIG_DRAM_BASE, e->size >> 10,
			   e->mm ? "data" : e->text ? "text" : "being filled");
}

void atrans_pool_show(struct seq_file *m)
{
	if (lo.end == lo.base && hi.end == hi.base) {
		seq_puts(m, "pool none\n");
		return;
	}
	mutex_lock(&pool_mutex);
	seq_printf(m, "pool allocs %lu fails %lu compactions %lu moves %lu (%lu KiB), longest %lu us\n",
		   pst.allocs, pst.fails, pst.compactions, pst.moves, pst.moved_bytes >> 10,
		   pst.move_us_max);
	if (lo.end != lo.base) {
		seq_printf(m, "pool lent %lu KiB in %lu (%lu KiB by the shrinker), grown %lu KiB in %lu, min %lu KiB, max %lu KiB\n",
			   pst.lent >> 10, pst.lends, pst.lent_scan >> 10, pst.grown >> 10, pst.grows,
			   pool_min >> 10, (lo.hi - lo.base) >> 10);
		pool_show(m, &lo);
	}
	if (hi.end != hi.base)
		pool_show(m, &hi);
	mutex_unlock(&pool_mutex);
}

/*
 * The high pool: PSRAM past the kernel's RAM, as the boot stub found it
 * (/chosen/rp2350,psram-high = <device offset, size>; absent or size 0 on
 * an 8 MiB chip). It must start at or past the kernel's RAM and end within
 * the 16 MiB the QMI addresses.
 */
static void __init pool_high_init(void)
{
	u32 v[2];
	unsigned long base, end;

	if (!pool_high || !of_chosen ||
	    of_property_read_u32_array(of_chosen, "rp2350,psram-high", v, 2) || !v[1])
		return;
	base = CONFIG_DRAM_BASE + PAGE_ALIGN(v[0]);
	end = CONFIG_DRAM_BASE + ((v[0] + (unsigned long)v[1]) & PAGE_MASK);
	if (base < (unsigned long)__va(memblock_end_of_DRAM()) || end <= base ||
	    end - CONFIG_DRAM_BASE > PSRAM_SIZE_MAX) {
		pr_warn("rp2350-atrans: ignoring rp2350,psram-high <%#x %#x>\n", v[0], v[1]);
		return;
	}
	hi.base = base;
	hi.end = hi.hi = end;
	pr_info("rp2350-atrans: high pool of %lu KiB at PSRAM %#lx\n", (end - base) >> 10,
		base - CONFIG_DRAM_BASE);
}

/* Take the pool from the page allocator (early, while memory is in one
 * piece). block_alloc_run(): rp2350-atrans.c's run allocator. */
void __init atrans_pool_init(void)
{
	unsigned long kva;

	pool_high_init();
	if (!pool_req)
		return;
	kva = block_alloc_run(pool_req);
	if (!kva) {
		pr_warn("rp2350-atrans: no room for a %lu KiB pool\n", pool_req >> 10);
		return;
	}
	lo.base = kva;
	lo.end = kva + pool_req;
	lo.hi = (unsigned long)__va(memblock_end_of_DRAM());
	pr_info("rp2350-atrans: pool of %lu KiB at %#lx\n", pool_req >> 10, kva);
}

/* (after pool_init: whatever touched the pools' memory before is gone from
 * the cache) */
static int __init atrans_pool_clean(void)
{
	pool_clean();
	return 0;
}
core_initcall_sync(atrans_pool_clean);

/*
 * Take lent space back: every 2 s, while the pool is below its boot size,
 * grow it into the free pages past its end, keeping the page allocator well
 * above its high watermark. (They are free only if nothing unmovable landed
 * there meanwhile; block_alloc() also grows the pool on demand.)
 */
static void pool_back_fn(struct work_struct *w);
static DECLARE_DELAYED_WORK(pool_back, pool_back_fn);

static void pool_back_fn(struct work_struct *w)
{
	unsigned long spare = 0, free = global_zone_page_state(NR_FREE_PAGES), keep = 0;
	struct zone *z;

	for_each_populated_zone(z)
		keep += high_wmark_pages(z);
	keep = 2 * keep + (512UL << 10 >> PAGE_SHIFT);
	if (free > keep)
		spare = (free - keep) << PAGE_SHIFT;
	if (spare && lo.end - lo.base < pool_req && mutex_trylock(&pool_mutex)) {
		pool_grow(&lo, min(spare, lo.base + pool_req - lo.end));
		mutex_unlock(&pool_mutex);
	}
	schedule_delayed_work(&pool_back, 2 * HZ);
}

static int __init atrans_pool_shrinker(void)
{
	struct shrinker *sh;

	if (lo.end == lo.base)
		return 0;
	sh = shrinker_alloc(0, "rp2350-atrans-pool");
	if (!sh)
		return -ENOMEM;
	sh->count_objects = pool_count;
	sh->scan_objects = pool_scan;
	sh->seeks = DEFAULT_SEEKS;
	sh->batch = 32;			/* lend 128 KiB at a time */
	shrinker_register(sh);
	schedule_delayed_work(&pool_back, 10 * HZ);
	return 0;
}
late_initcall(atrans_pool_shrinker);
