// SPDX-License-Identifier: GPL-2.0
/*
 * The SRAM the kernel image leaves free: user tasks' kernel stacks
 * (CONFIG_RP2350_SRAM_STACKS) and an ATRANS program's SRAM text
 * (CONFIG_RP2350_SRAM_UTEXT).
 *
 * The SRAM from the end of the kernel's hot code (.sram.text) up to the
 * I/O area at 0x20068000 is described by the sram-text node (build.sh
 * fills in its reg). Without the HDMI display it would otherwise sit
 * unused: the FDPIC busybox no longer fits there. With the display on,
 * the boot stub has already cut the node down to what is below the
 * display's area (boot/src/fdt.rs), so whatever is taken here never
 * overlaps it. CONFIG_RP2350_GLASS_UTEXT reserves space below the
 * framebuffer for both uses, with a different ATRANS link address.
 *
 * Before the platform devices are made from the tree, this takes that
 * SRAM past the node's first 4 KiB and leaves the node (the sram-text
 * MTD, mtd0, which keeps its number) only what is below:
 *
 * - SRAM text: [RP2350_SRAM_UTEXT, RP2350_SRAM_UTEXT_END), fixed, where one
 *   ATRANS program at a time runs its hottest code (rp2350-atrans.c):
 *   busybox-atrans-sram, the shell, when overlay-init binds it over
 *   busybox-atrans (it does when /proc/sram says "text ok").
 * - Kernel stacks: the rest, in 8 KiB slots. Each slot is the kernel stack
 *   of one task forked by an ATRANS process (a shell, an ssh session, what
 *   they run), while a slot is free, once "stacks on" has been written to
 *   /proc/sram (S95sram, at the end of the boot: the daemons started
 *   before would keep their slots for good). Kernel threads, FDPIC
 *   processes' children (init's gettys, telnetd's logins), and everything
 *   once the slots are gone get theirs from the page allocator as usual.
 *
 * Why: everything in PSRAM and flash goes through the 16 KiB XIP cache,
 * which every ATRANS switch cleans and empties. A task's kernel stack is
 * written on every syscall and interrupt, so its lines are dirty at each
 * flush (a PSRAM write each) and missing after it; the shell's code misses
 * there all the time. SRAM is neither cached nor flushed.
 *
 * SRAM has no struct page: fork.c (patched by apply.sh) frees these stacks
 * here and leaves them out of NR_KERNEL_STACK_KB.
 *
 *   cat /proc/sram    the SRAM text, and the stack slots: in use, most in
 *                     use, page allocator fallbacks
 *   echo "stacks on" > /proc/sram    hand out slots from now on ("off": stop)
 */
#include <linux/init.h>
#include <linux/kernel.h>
#include <linux/mm_types.h>
#include <linux/of.h>
#include <linux/proc_fs.h>
#include <linux/sched.h>
#include <linux/seq_file.h>
#include <linux/slab.h>
#include <linux/spinlock.h>
#include <linux/string.h>
#include <linux/thread_info.h>
#include <linux/uaccess.h>
#include <asm/rp2350-sram.h>

#define SRAM_TEXT_KEEP	4096		/* what the sram-text MTD keeps at least */
#define SRAM_END	0x20068000UL	/* the I/O area */
#define MAX_SLOTS	32

static unsigned long pool_base, pool_end;	/* [base, end): the slots */
static unsigned int nslots;
static u32 free_mask;				/* bit n: slot n free */
static unsigned int in_use, peak;
static unsigned long allocs, fallbacks;
static DEFINE_SPINLOCK(pool_lock);
static bool utext_ok;
static bool stacks_on;			/* /proc/sram: hand out slots */

bool rp2350_sram_stack(const void *p)
{
	return (unsigned long)p - pool_base < pool_end - pool_base;
}

/* A stack for the task current is forking, or NULL: the page allocator's. */
void *rp2350_sram_stack_alloc(void)
{
	unsigned long flags;
	void *s = NULL;
	int n;

	if (!nslots || !READ_ONCE(stacks_on) || (current->flags & PF_KTHREAD) || !current->mm)
		return NULL;
#ifdef CONFIG_RP2350_ATRANS
	if (!current->mm->context.atrans)
		return NULL;		/* forked by an FDPIC process: a daemon, a getty */
#endif
	spin_lock_irqsave(&pool_lock, flags);
	if (free_mask) {
		n = __ffs(free_mask);
		free_mask &= ~BIT(n);
		if (++in_use > peak)
			peak = in_use;
		allocs++;
		s = (void *)(pool_base + n * THREAD_SIZE);
	} else {
		fallbacks++;
	}
	spin_unlock_irqrestore(&pool_lock, flags);
	if (s)
		memset(s, 0, THREAD_SIZE);	/* as THREADINFO_GFP's __GFP_ZERO */
	return s;
}

void rp2350_sram_stack_free(void *p)
{
	unsigned long flags;
	unsigned int n = ((unsigned long)p - pool_base) / THREAD_SIZE;

	spin_lock_irqsave(&pool_lock, flags);
	WARN_ON(free_mask & BIT(n));
	free_mask |= BIT(n);
	in_use--;
	spin_unlock_irqrestore(&pool_lock, flags);
}

#ifdef CONFIG_RP2350_SRAM_UTEXT
bool rp2350_sram_utext_ok(void)
{
	return utext_ok;
}
#endif

static int sram_show(struct seq_file *m, void *v)
{
	if (utext_ok)
		/* "text ok" selects busybox-atrans-sram in overlay-init. */
		seq_printf(m, "text %s %08lx-%08lx\n",
			   IS_ENABLED(CONFIG_RP2350_GLASS_UTEXT) ? "glass" : "ok",
			   RP2350_SRAM_UTEXT, RP2350_SRAM_UTEXT_END);
	else
		seq_puts(m, "text off\n");
	seq_printf(m, "stacks %u at %08lx-%08lx, %s, in use %u, most %u\n", nslots, pool_base,
		   pool_end, stacks_on ? "on" : "off", in_use, peak);
	seq_printf(m, "sram stacks %lu, page allocator (slots full) %lu\n", allocs, fallbacks);
	return 0;
}

static int sram_open(struct inode *inode, struct file *file)
{
	return single_open(file, sram_show, NULL);
}

static ssize_t sram_write(struct file *file, const char __user *ubuf, size_t len, loff_t *pos)
{
	char s[16];

	if (len >= sizeof(s) || copy_from_user(s, ubuf, len))
		return -EINVAL;
	s[len] = 0;
	if (sysfs_streq(s, "stacks on"))
		WRITE_ONCE(stacks_on, true);
	else if (sysfs_streq(s, "stacks off"))
		WRITE_ONCE(stacks_on, false);
	else
		return -EINVAL;
	return len;
}

static const struct proc_ops sram_ops = {
	.proc_open = sram_open,
	.proc_read = seq_read,
	.proc_lseek = seq_lseek,
	.proc_release = single_release,
	.proc_write = sram_write,
};

/* the sram-text MTD: [base, base + size) */
static int __init sram_text_set(struct device_node *np, unsigned long base, unsigned long size)
{
	struct property *new;
	__be32 *v;

	new = kzalloc(sizeof(*new) + 2 * sizeof(__be32), GFP_KERNEL);
	if (!new)
		return -ENOMEM;
	v = (__be32 *)(new + 1);
	v[0] = cpu_to_be32(base);
	v[1] = cpu_to_be32(size);
	new->name = kstrdup("reg", GFP_KERNEL);
	new->length = 2 * sizeof(__be32);
	new->value = v;
	if (!new->name || of_update_property(np, new)) {
		kfree(new->name);
		kfree(new);
		return -ENOMEM;
	}
	return 0;
}

/*
 * Runs at core_initcall, before of_platform_populate (arch_initcall_sync)
 * makes the MTD's resource from the node's reg.
 */
static int __init rp2350_sram_init(void)
{
	struct device_node *np, *disp;
	unsigned long base, end, start, send;
	u32 reg[2], dbase;

	np = of_find_node_by_name(NULL, "sram-text");
	if (!np)
		return 0;
	if (of_property_read_u32_array(np, "reg", reg, 2))
		goto out;
	base = reg[0];
	end = min_t(unsigned long, base + reg[1], SRAM_END);
	/*
	 * The stub has cut sram-text below the display's area when the
	 * display is on; never reach into that area anyway.
	 */
	disp = of_find_compatible_node(NULL, NULL, "raspberrypi,rp2350-glass");
	if (disp && of_device_is_available(disp) && !of_property_read_u32(disp, "reg", &dbase) &&
	    end > dbase)
		end = dbase;
	of_node_put(disp);
	start = ALIGN(base + SRAM_TEXT_KEEP, THREAD_SIZE);
	if (start >= end)
		goto none;
	send = end;
	if (IS_ENABLED(CONFIG_RP2350_SRAM_UTEXT) && start <= RP2350_SRAM_UTEXT &&
	    end >= RP2350_SRAM_UTEXT_END) {
		utext_ok = true;
		send = RP2350_SRAM_UTEXT;
	}
	if (IS_ENABLED(CONFIG_RP2350_SRAM_STACKS) && send >= start + THREAD_SIZE)
		nslots = min_t(unsigned long, (send - start) / THREAD_SIZE, MAX_SLOTS);
	if (!utext_ok && !nslots)
		goto none;
	if (sram_text_set(np, base, start - base)) {
		utext_ok = false;
		nslots = 0;
		goto out;
	}
	pool_base = start;
	pool_end = start + nslots * THREAD_SIZE;
	free_mask = nslots == 32 ? ~0U : BIT(nslots) - 1;
	pr_info("rp2350-sram: sram-text %08lx-%08lx, %u kernel stacks at %08lx-%08lx, SRAM text %s\n",
		base, start, nslots, pool_base, pool_end, utext_ok ? "on" : "off");
	goto out;
none:
	pr_info("rp2350-sram: no free SRAM for stacks or text (sram-text %08lx-%08lx)\n",
		base, base + reg[1]);
out:
	of_node_put(np);
	return 0;
}
core_initcall(rp2350_sram_init);

static int __init rp2350_sram_proc(void)
{
	proc_create("sram", 0644, NULL, &sram_ops);
	return 0;
}
fs_initcall(rp2350_sram_proc);
