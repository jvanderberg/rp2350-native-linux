// SPDX-License-Identifier: GPL-2.0
/*
 * Raspberry Pi RP2350 (Cortex-M33 cores), device tree machine.
 */
#include <linux/bits.h>
#include <linux/delay.h>
#include <linux/init.h>
#include <linux/io.h>
#include <linux/iopoll.h>
#include <linux/mutex.h>
#include <linux/of.h>
#include <linux/printk.h>
#include <linux/proc_fs.h>
#include <linux/reboot.h>
#include <linux/seq_file.h>
#include <linux/slab.h>
#include <linux/string.h>
#include <linux/timer.h>
#include <linux/uaccess.h>
#include <asm/mach/arch.h>
#include <asm/v7m.h>

#define RP_PSM_FRCE_OFF		((void __iomem *)0x40018004)
#define RP_PSM_WDSEL		((void __iomem *)0x40018008)
#define RP_ALIAS_SET		0x2000
#define RP_ALIAS_CLR		0x3000
#define PSM_PROC1		BIT(24)
#define RP_WATCHDOG_CTRL	((void __iomem *)0x400d8000)
#define RP_WATCHDOG_LOAD	((void __iomem *)0x400d8004)
#define WATCHDOG_ENABLE		BIT(30)
#define WATCHDOG_LOAD_MAX	0x00ffffff
/*
 * What one boot tells the next, in POWMAN's scratch registers (boot/src/boot.rs
 * has the same values): SCRATCH0 counts boots that didn't reach init
 * (BOOTS_MAGIC | n), SCRATCH1 holds a request for the next boot.
 */
#define RP_POWMAN_SCRATCH0	((void __iomem *)0x401000b0)
#define RP_POWMAN_SCRATCH1	((void __iomem *)0x401000b4)
#define BOOTS_MAGIC		0xb0070000
#define REQ_SETUP		0x53455455
#define REQ_BOOTSEL		0x4c455342	/* the bootrom's USB BOOTSEL mode */
#define REQ_APPLY_CONFIG	0x43464721	/* commit staged SRAM config to flash */
#define REQ_APPLY_SETUP		0x43464753	/* commit staged config, then open setup */
/* Live board config sector (uncached XIP read) and reboot-time SRAM handoff slot
 * (inside IO NET_TX_RING, written only at restart right before watchdog reset) */
#define RP_CONFIG_FLASH_NC	((const void __iomem *)0x143ff000)
#define RP_STAGED_CONFIG_SRAM	((void __iomem *)0x2006a000)
#define RP_CONFIG_LEN		1024
#define RP_CONFIG_MAGIC		0x46435052U	/* "RPCF" LE */
#define RP_CONFIG_VERSION	1U
/* every PSM domain but the ring and crystal oscillators (bits 2, 3) */
#define WDSEL_ALL_BUT_OSC	(GENMASK(24, 0) & ~(BIT(2) | BIT(3)))
#define WATCHDOG_TRIGGER	BIT(31)
/* the console ring (rp2350-ringcon.c): core 1 consumes at out_head */
#define RP_RCON_OUT_HEAD	((void __iomem *)0x20080010)
#define RP_RCON_OUT_TAIL	((void __iomem *)0x20080014)

static u8 staged_cfg[RP_CONFIG_LEN];
static bool staged_cfg_valid;
static DEFINE_MUTEX(staged_cfg_lock);

static u32 rp2350_crc32_ieee(const u8 *buf, size_t len)
{
	u32 crc = ~0U;
	size_t i;
	int b;

	for (i = 0; i < len; i++) {
		crc ^= buf[i];
		for (b = 0; b < 8; b++)
			crc = (crc & 1) ? ((crc >> 1) ^ 0xedb88320U) : (crc >> 1);
	}
	return ~crc;
}

static bool rp2350_config_header_ok(const u8 *buf)
{
	u32 magic = (u32)buf[0] | ((u32)buf[1] << 8) | ((u32)buf[2] << 16) | ((u32)buf[3] << 24);
	u16 ver = (u16)buf[4] | ((u16)buf[5] << 8);
	u16 len = (u16)buf[6] | ((u16)buf[7] << 8);
	u32 crc = (u32)buf[8] | ((u32)buf[9] << 8) | ((u32)buf[10] << 16) | ((u32)buf[11] << 24);

	if (magic != RP_CONFIG_MAGIC || ver != RP_CONFIG_VERSION || len != RP_CONFIG_LEN)
		return false;
	return rp2350_crc32_ieee(buf + 12, RP_CONFIG_LEN - 12) == crc;
}

/*
 * The handoff overlaps the first NET_TX_RING slot. Keep core 1 in reset
 * while copying so it cannot transmit any part of the config.
 */
static bool rp2350_handoff_config(void)
{
	u32 off;
	bool held;
	size_t i;

	writel(PSM_PROC1, RP_PSM_FRCE_OFF + RP_ALIAS_SET);
	held = !readl_poll_timeout_atomic(RP_PSM_FRCE_OFF, off, off & PSM_PROC1, 1, 100);
	if (held) {
		dsb(sy);
		for (i = 0; i < RP_CONFIG_LEN; i += 4) {
			u32 w = (u32)staged_cfg[i] |
				((u32)staged_cfg[i + 1] << 8) |
				((u32)staged_cfg[i + 2] << 16) |
				((u32)staged_cfg[i + 3] << 24);
			writel(w, RP_STAGED_CONFIG_SRAM + i);
		}
		dsb(sy);
	}

	/*
	 * Release into the ROM's FIFO wait even if assertion timed out.
	 * The A2 ROM checks the entire FRCE_OFF register on reboot.
	 */
	writel(PSM_PROC1, RP_PSM_FRCE_OFF + RP_ALIAS_CLR);
	if (readl_poll_timeout_atomic(RP_PSM_FRCE_OFF, off, !(off & PSM_PROC1), 1, 100))
		return false;
	return held;
}

/*
 * Restart: a whole-chip reset through the watchdog, as the Pico SDK's
 * watchdog_reboot does: both cores and every peripheral but the
 * oscillators, then the bootrom and the boot stub as at power-on.
 * SYSRESETREQ (armv7m_restart) doesn't reset what core 1 runs (USB, PIO0,
 * SPI1, the SIO), so the next boot could start with them busy.
 */
static void rp2350_restart(enum reboot_mode mode, const char *cmd)
{
	int ms;
	u32 scratch = readl(RP_POWMAN_SCRATCH1);
	bool cmd_bootsel = cmd && !strcmp(cmd, "bootsel");
	bool cmd_setup = cmd && !strcmp(cmd, "config");
	bool want_bootsel = cmd_bootsel || (!cmd_setup && scratch == REQ_BOOTSEL);
	bool want_setup = cmd_setup || (!cmd_bootsel && scratch == REQ_SETUP);

	/* the reset stops core 1 too: let it send the console's last lines
	 * ("reboot: Restarting system") first, for up to 100 ms (it may have
	 * no USB host to send them to) */
	for (ms = 0; ms < 100 && readl(RP_RCON_OUT_HEAD) != readl(RP_RCON_OUT_TAIL); ms++)
		mdelay(1);

	/*
	 * RESTART2 "config" opens the stub's setup screen on the next boot.
	 * "bootsel" goes straight to USB BOOTSEL, skipping any staged config.
	 */
	if (want_bootsel) {
		writel(REQ_BOOTSEL, RP_POWMAN_SCRATCH1);
	} else if (READ_ONCE(staged_cfg_valid)) {
		u32 req = want_setup ? REQ_APPLY_SETUP : REQ_APPLY_CONFIG;

		if (!rp2350_handoff_config())
			req = REQ_SETUP;
		writel(req, RP_POWMAN_SCRATCH1);
	} else if (want_setup) {
		writel(REQ_SETUP, RP_POWMAN_SCRATCH1);
	}

	writel(WDSEL_ALL_BUT_OSC, RP_PSM_WDSEL);
	writel(WATCHDOG_TRIGGER, RP_WATCHDOG_CTRL);
	for (;;)
		wfi();
}

/*
 * The boot watchdog. The boot stub starts the watchdog (about 16.7 s) just
 * before it starts the kernel, when the device tree has
 * /chosen/rp2350,boot-watchdog. It is fed here from early on, by a timer,
 * until /sbin/overlay-init writes /proc/rp2350/boot_ok; then it is stopped
 * and the stub's count of boots that didn't get that far is zeroed. The
 * timer feeds it for BOOT_WD_FEEDS seconds at most, so a boot that never
 * gets there resets the board too, not only a hang with interrupts off or
 * a panic; after two such boots in a row the stub opens its setup screen
 * instead of booting.
 */
#define BOOT_WD_FEEDS		120
static struct timer_list boot_wd;
static bool boot_wd_on;
static unsigned int boot_wd_fed;

static void boot_wd_feed(struct timer_list *t)
{
	writel(WATCHDOG_LOAD_MAX, RP_WATCHDOG_LOAD);
	if (++boot_wd_fed < BOOT_WD_FEEDS)
		mod_timer(t, jiffies + HZ);
	else
		pr_warn("rp2350: no boot_ok in %u s; the watchdog will reset the board\n",
			BOOT_WD_FEEDS);
}

static ssize_t boot_ok_write(struct file *f, const char __user *buf, size_t n, loff_t *pos)
{
	if (boot_wd_on) {
		timer_delete_sync(&boot_wd);
		writel(readl(RP_WATCHDOG_CTRL) & ~WATCHDOG_ENABLE, RP_WATCHDOG_CTRL);
		boot_wd_on = false;
	}
	writel(BOOTS_MAGIC, RP_POWMAN_SCRATCH0);
	return n;
}

static int boot_ok_show(struct seq_file *m, void *v)
{
	u32 b = readl(RP_POWMAN_SCRATCH0);

	seq_printf(m, "%u\n", (b & 0xffff0000) == BOOTS_MAGIC ? b & 0xffff : 0);
	return 0;
}

static int boot_ok_open(struct inode *inode, struct file *f)
{
	return single_open(f, boot_ok_show, NULL);
}

static const struct proc_ops boot_ok_ops = {
	.proc_open = boot_ok_open,
	.proc_read = seq_read,
	.proc_lseek = seq_lseek,
	.proc_release = single_release,
	.proc_write = boot_ok_write,
};

/* "config": the next boot opens the stub's setup screen (`reboot config`);
 * "bootsel": the boot stub goes to the bootrom's USB BOOTSEL mode
 * (`reboot bootsel`); "normal": neither */
static ssize_t next_boot_write(struct file *f, const char __user *buf, size_t n, loff_t *pos)
{
	char k[16];
	size_t len = min(n, sizeof(k) - 1);

	if (copy_from_user(k, buf, len))
		return -EFAULT;
	k[len] = 0;
	strim(k);
	if (!strcmp(k, "config"))
		writel(REQ_SETUP, RP_POWMAN_SCRATCH1);
	else if (!strcmp(k, "bootsel"))
		writel(REQ_BOOTSEL, RP_POWMAN_SCRATCH1);
	else if (!strcmp(k, "normal"))
		writel(0, RP_POWMAN_SCRATCH1);
	else
		return -EINVAL;
	return n;
}

static int next_boot_show(struct seq_file *m, void *v)
{
	u32 r = readl(RP_POWMAN_SCRATCH1);

	seq_puts(m, r == REQ_SETUP ? "config\n" : r == REQ_BOOTSEL ? "bootsel\n" : "normal\n");
	return 0;
}

static int next_boot_open(struct inode *inode, struct file *f)
{
	return single_open(f, next_boot_show, NULL);
}

static const struct proc_ops next_boot_ops = {
	.proc_open = next_boot_open,
	.proc_read = seq_read,
	.proc_lseek = seq_lseek,
	.proc_release = single_release,
	.proc_write = next_boot_write,
};

/*
 * Root's password hash, from the stub's setup (boot/src/fdt.rs puts it in
 * /chosen/rp2350,root-hash, "" for none). /proc/device-tree is readable by
 * everyone, so the property comes out of the live tree (and its value is
 * wiped there) and the hash is offered to root alone, as
 * /proc/rp2350/root_hash, which overlay-init puts in /etc/shadow.
 */
static char *root_hash;

static void __init rp2350_take_root_hash(void)
{
	struct property *p = of_chosen ? of_find_property(of_chosen, "rp2350,root-hash", NULL) : NULL;

	if (!p)
		return;
	if (p->length > 1 && ((char *)p->value)[p->length - 1] == 0)
		root_hash = kstrdup(p->value, GFP_KERNEL);
	of_remove_property(of_chosen, p);
	memzero_explicit(p->value, p->length);
}

static int root_hash_show(struct seq_file *m, void *v)
{
	seq_printf(m, "%s\n", root_hash);
	return 0;
}

/*
 * /proc/rp2350/config (root-only, 0600):
 * - read: returns the staged 1024-byte RPCF image if one is pending for the
 *   next reboot, else reads the live board config sector directly from
 *   uncached XIP flash (0x143ff000).
 * - write: validates a 1024-byte RPCF image (magic, version, length, IEEE
 *   CRC-32) and stages it in kernel RAM for rp2350_restart() to hand off to
 *   the boot stub across reset. Writing 0 bytes clears a staged config.
 */
static ssize_t config_proc_read(struct file *f, char __user *buf, size_t n, loff_t *pos)
{
	u8 *tmp;
	size_t i, avail, take;

	if (*pos < 0 || *pos >= RP_CONFIG_LEN || n == 0)
		return 0;
	avail = RP_CONFIG_LEN - (size_t)*pos;
	take = min(n, avail);
	tmp = kmalloc(RP_CONFIG_LEN, GFP_KERNEL);
	if (!tmp)
		return -ENOMEM;

	mutex_lock(&staged_cfg_lock);
	if (READ_ONCE(staged_cfg_valid)) {
		memcpy(tmp, staged_cfg, RP_CONFIG_LEN);
	} else {
		for (i = 0; i < RP_CONFIG_LEN; i += 4) {
			u32 w = readl(RP_CONFIG_FLASH_NC + i);
			tmp[i] = w & 0xff;
			tmp[i + 1] = (w >> 8) & 0xff;
			tmp[i + 2] = (w >> 16) & 0xff;
			tmp[i + 3] = (w >> 24) & 0xff;
		}
	}
	mutex_unlock(&staged_cfg_lock);

	if (copy_to_user(buf, tmp + (size_t)*pos, take)) {
		kfree_sensitive(tmp);
		return -EFAULT;
	}
	kfree_sensitive(tmp);
	*pos += take;
	return take;
}

static ssize_t config_proc_write(struct file *f, const char __user *buf, size_t n, loff_t *pos)
{
	u8 *tmp;

	if (*pos != 0)
		return -EINVAL;
	if (n == 0) {
		mutex_lock(&staged_cfg_lock);
		WRITE_ONCE(staged_cfg_valid, false);
		smp_wmb();
		memzero_explicit(staged_cfg, sizeof(staged_cfg));
		mutex_unlock(&staged_cfg_lock);
		return 0;
	}
	if (n <= 6) {
		char k[8];

		if (copy_from_user(k, buf, n))
			return -EFAULT;
		k[n] = 0;
		strim(k);
		if (!strcmp(k, "clear")) {
			mutex_lock(&staged_cfg_lock);
			WRITE_ONCE(staged_cfg_valid, false);
			smp_wmb();
			memzero_explicit(staged_cfg, sizeof(staged_cfg));
			mutex_unlock(&staged_cfg_lock);
			return n;
		}
		return -EINVAL;
	}
	if (n != RP_CONFIG_LEN)
		return -EINVAL;
	tmp = kmalloc(RP_CONFIG_LEN, GFP_KERNEL);
	if (!tmp)
		return -ENOMEM;
	if (copy_from_user(tmp, buf, RP_CONFIG_LEN)) {
		kfree_sensitive(tmp);
		return -EFAULT;
	}
	if (!rp2350_config_header_ok(tmp)) {
		kfree_sensitive(tmp);
		return -EINVAL;
	}

	mutex_lock(&staged_cfg_lock);
	WRITE_ONCE(staged_cfg_valid, false);
	smp_wmb();
	memcpy(staged_cfg, tmp, RP_CONFIG_LEN);
	smp_wmb();
	WRITE_ONCE(staged_cfg_valid, true);
	mutex_unlock(&staged_cfg_lock);
	kfree_sensitive(tmp);
	*pos = RP_CONFIG_LEN;
	return RP_CONFIG_LEN;
}

static const struct proc_ops config_proc_ops = {
	.proc_read = config_proc_read,
	.proc_write = config_proc_write,
	.proc_lseek = default_llseek,
};

static int __init rp2350_boot_init(void)
{
	struct proc_dir_entry *d, *cfg_pde;

	if (readl(RP_WATCHDOG_CTRL) & WATCHDOG_ENABLE) {
		boot_wd_on = true;
		timer_setup(&boot_wd, boot_wd_feed, 0);
		boot_wd_feed(&boot_wd);
	}
	rp2350_take_root_hash();
	d = proc_mkdir("rp2350", NULL);
	if (!d)
		return -ENOMEM;
	proc_create("boot_ok", 0600, d, &boot_ok_ops);
	proc_create("next_boot", 0600, d, &next_boot_ops);
	cfg_pde = proc_create("config", 0600, d, &config_proc_ops);
	if (cfg_pde)
		proc_set_size(cfg_pde, RP_CONFIG_LEN);
	if (root_hash)
		proc_create_single("root_hash", 0400, d, root_hash_show);
	return 0;
}
core_initcall(rp2350_boot_init);

static const char *const rp2350_compat[] __initconst = {
	"raspberrypi,rp2350",
	NULL
};

DT_MACHINE_START(RP2350DT, "RP2350 (Device Tree Support)")
	.dt_compat = rp2350_compat,
	.restart = rp2350_restart,
MACHINE_END
