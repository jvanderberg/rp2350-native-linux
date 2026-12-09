// SPDX-License-Identifier: GPL-2.0-only
/*
 * /dev/sound: Linux driver for core 1's I2S audio engine (boot/src/sound.rs,
 * boot/synth/). Core 1 runs a 9-channel OPL2 (YM3812) FM synthesizer, 8
 * waveform/tone voices, and an 8-channel resampling PCM mixer on PIO2 +
 * DMA channel 6 at 32 kHz.
 *
 * Buffers uploaded by user space (IMF music, AdLib SFX, PC Speaker sequences,
 * PCM sample clips) are copied into kernel PSRAM (0x11400000..), which core 1
 * reads directly through the shared XIP cache. Before freeing or replacing
 * any buffer, we send a STOP command and wait for RPIO_SND_HEAD == TAIL so
 * core 1 is guaranteed not to dereference freed memory.
 */

#include <asm/barrier.h>
#include <linux/atomic.h>
#include <linux/delay.h>
#include <linux/fs.h>
#include <linux/io.h>
#include <linux/jiffies.h>
#include <linux/log2.h>
#include <linux/math64.h>
#include <linux/miscdevice.h>
#include <linux/module.h>
#include <linux/mutex.h>
#include <linux/of.h>
#include <linux/platform_device.h>
#include <linux/slab.h>
#include <linux/string.h>
#include <linux/uaccess.h>

#include "rp2350-io.h"
#include "rp2350-sound.h"

/* Core-1 command opcodes (boot/synth/src/lib.rs) */
#define CMD_RESET		0
#define CMD_VOICE		1
#define CMD_OPL_WRITE		2
#define CMD_OPL_MUSIC		3
#define CMD_OPL_SFX		4
#define CMD_PCSPK_SEQ		5
#define CMD_PCM_PLAY		6
#define CMD_PCM_CTL		7
#define CMD_PCM_STREAM		8

#define MAX_MUSIC_LEN		(64 * 1024)
#define MAX_SFX_LEN		(16 * 1024)
#define MAX_SAMPLE_LEN		(64 * 1024)
#define MAX_SAMPLE_POOL		(512 * 1024)
#define MIN_STREAM_FRAMES	256u
#define DEFAULT_STREAM_FRAMES	8192u
#define MAX_STREAM_FRAMES	16384u

enum rpsnd_stream_state {
	RPSND_STREAM_IDLE = 0,
	RPSND_STREAM_ACTIVE,
	RPSND_STREAM_EOF,
	RPSND_STREAM_UNCERTAIN,	/* START or STOP timed out; buffer retained until synced stop */
};

struct rpsnd_sample {
	void *data;
	u32 len;
	u16 rate_hz;
	u8 fmt;
};

struct rpsnd {
	void __iomem *io;
	struct miscdevice misc;
	struct mutex lock;
	atomic_t opened;

	/* Owned kernel PSRAM buffers read by core 1 */
	struct rpsnd_sample samples[RP_SND_MAX_SAMPLES];
	u32 sample_bytes;
	int chan_slot[RP_SND_NUM_PCM];	/* sample slot bound to each PCM ch, or -1 */
	u8 next_auto_ch;

	void *music_buf;
	void *sfx_buf;
	void *pcspk_buf;

	void *stream_buf;
	u32 stream_cap;			/* power-of-2 stereo frames */
	u32 stream_wr;			/* free-running stereo frames written */
	enum rpsnd_stream_state stream_state;

	/* Track sustained voices so close() silences stuck notes without
	 * cutting off finite shell `echo "tone 440 250" > /dev/sound` beeps. */
	u8 sustained_voices;
	bool used_opl;
	bool has_stream;
	bool dirty;			/* prior close timed out; must sync teardown before reuse */
};

static struct rpsnd *g_snd;

static int rpsnd_send(struct rpsnd *s, u32 w0, u32 w1, u32 w2, u32 w3)
{
	unsigned long deadline = jiffies + msecs_to_jiffies(500);
	u32 tail = readl(s->io + RPIO_SND_TAIL);
	void __iomem *slot;

	while ((u32)(tail - readl(s->io + RPIO_SND_HEAD)) >= RPIO_SND_SLOTS) {
		if (time_after(jiffies, deadline))
			return -ETIMEDOUT;
		usleep_range(50, 200);
	}
	slot = s->io + RPIO_SND_RING + (tail % RPIO_SND_SLOTS) * RPIO_SND_SLOT;
	writel(w0, slot);
	writel(w1, slot + 4);
	writel(w2, slot + 8);
	writel(w3, slot + 12);
	/* Hardware barrier: on UP ARMv8-M wmb() is only a compiler barrier,
	 * but core 1 reads the slot and referenced PSRAM buffers concurrently. */
	dsb(sy);
	writel(tail + 1, s->io + RPIO_SND_TAIL);
	dsb(sy);
	rpio_ring_core1(RPIO_BELL1_SND);
	return 0;
}

static int rpsnd_sync(struct rpsnd *s)
{
	unsigned long deadline = jiffies + msecs_to_jiffies(500);
	u32 tail = readl(s->io + RPIO_SND_TAIL);

	while (readl(s->io + RPIO_SND_HEAD) != tail) {
		if (time_after(jiffies, deadline))
			return -ETIMEDOUT;
		usleep_range(50, 200);
	}
	dmb(sy);
	return 0;
}

static int rpsnd_free_slot(struct rpsnd *s, u32 id)
{
	int ch, ret;

	if (id >= RP_SND_MAX_SAMPLES || !s->samples[id].data)
		return 0;
	for (ch = 0; ch < RP_SND_NUM_PCM; ch++) {
		if (s->chan_slot[ch] == (int)id) {
			ret = rpsnd_send(s, CMD_PCM_CTL | ((u32)ch << 8), 0, 0, 0);
			if (ret)
				return ret;
			s->chan_slot[ch] = -1;
		}
	}
	/* Always drain any pending PCM_PLAY/STOP/RESET commands before freeing
	 * so core 1 cannot still hold a pointer to this slot from an earlier command. */
	ret = rpsnd_sync(s);
	if (ret)
		return ret;
	s->sample_bytes -= s->samples[id].len;
	kfree(s->samples[id].data);
	s->samples[id].data = NULL;
	s->samples[id].len = 0;
	return 0;
}

static void rpsnd_stream_reset_local(struct rpsnd *s)
{
	kfree(s->stream_buf);
	s->stream_buf = NULL;
	s->stream_cap = 0;
	s->stream_wr = 0;
	s->stream_state = RPSND_STREAM_IDLE;
	if (s->has_stream) {
		writel(0, s->io + RPIO_SND_STREAM_WR);
		dsb(sy);
	}
}

static int rpsnd_stream_stop(struct rpsnd *s)
{
	int ret;

	if (!s->has_stream)
		return -EOPNOTSUPP;
	ret = rpsnd_send(s, CMD_PCM_STREAM, 0, 0, 0);
	if (!ret && (s->stream_buf || s->stream_state != RPSND_STREAM_IDLE))
		ret = rpsnd_sync(s);
	if (ret) {
		if (s->stream_buf)
			s->stream_state = RPSND_STREAM_UNCERTAIN;
		return ret;
	}
	rpsnd_stream_reset_local(s);
	return 0;
}

static void rpsnd_stream_query(struct rpsnd *s, u32 *space, u32 *queued, u8 *active)
{
	u32 rd, used, act;

	act = readl(s->io + RPIO_SND_ACTIVE);
	if (active)
		*active = (act & RP_SND_ACT_STREAM) ? 1 : 0;
	if (!s->stream_buf || !s->stream_cap ||
	    s->stream_state == RPSND_STREAM_IDLE ||
	    s->stream_state == RPSND_STREAM_UNCERTAIN) {
		if (space)
			*space = 0;
		if (queued)
			*queued = 0;
		return;
	}
	rd = readl(s->io + RPIO_SND_STREAM_RD);
	/* Acquire before reclaiming ring slots core 1 has moved past. */
	dmb(sy);
	used = s->stream_wr - rd;
	if (used > s->stream_cap)
		used = s->stream_cap;
	if (queued)
		*queued = used;
	if (space)
		*space = (s->stream_state == RPSND_STREAM_EOF) ? 0 : (s->stream_cap - used);
}

static int rpsnd_free_all(struct rpsnd *s)
{
	u32 i;
	int ret = 0;

	/* Stop all buffered playback, OPL, and sustained voices on core 1 */
	ret = rpsnd_send(s, CMD_PCM_CTL | (0xffu << 8), 0, 0, 0);
	if (!ret && s->has_stream)
		ret = rpsnd_send(s, CMD_PCM_STREAM, 0, 0, 0);
	if (!ret)
		ret = rpsnd_send(s, CMD_OPL_MUSIC, 0, 0, 0);
	if (!ret)
		ret = rpsnd_send(s, CMD_OPL_SFX, 0, 0, 0);
	if (!ret)
		ret = rpsnd_send(s, CMD_PCSPK_SEQ, 0, 0, 0);
	if (!ret) {
		if (s->used_opl) {
			ret = rpsnd_send(s, CMD_RESET, 0, 0, 0);
		} else {
			for (i = 0; i < RP_SND_NUM_VOICES && !ret; i++) {
				if (s->sustained_voices & (1u << i))
					ret = rpsnd_send(s, CMD_VOICE | (i << 8), 0, 0, 0);
			}
		}
	}
	if (!ret)
		ret = rpsnd_sync(s);
	if (ret) {
		pr_warn("rp2350-sound: core 1 did not ack stop on close; retaining buffers\n");
		if (s->stream_buf)
			s->stream_state = RPSND_STREAM_UNCERTAIN;
		s->dirty = true;
		return ret;
	}

	kfree(s->music_buf);
	s->music_buf = NULL;
	kfree(s->sfx_buf);
	s->sfx_buf = NULL;
	kfree(s->pcspk_buf);
	s->pcspk_buf = NULL;
	rpsnd_stream_reset_local(s);
	for (i = 0; i < RP_SND_MAX_SAMPLES; i++) {
		kfree(s->samples[i].data);
		s->samples[i].data = NULL;
		s->samples[i].len = 0;
	}
	s->sample_bytes = 0;
	for (i = 0; i < RP_SND_NUM_PCM; i++)
		s->chan_slot[i] = -1;
	s->sustained_voices = 0;
	s->used_opl = false;
	s->dirty = false;
	return 0;
}

static int rpsnd_open(struct inode *inode, struct file *file)
{
	struct rpsnd *s = g_snd;
	int ret = 0;

	if (!s || !readl(s->io + RPIO_SND_READY))
		return -ENODEV;
	if (atomic_cmpxchg(&s->opened, 0, 1) != 0)
		return -EBUSY;
	if (mutex_lock_interruptible(&s->lock)) {
		atomic_set(&s->opened, 0);
		return -ERESTARTSYS;
	}
	if (s->dirty)
		ret = rpsnd_free_all(s);
	mutex_unlock(&s->lock);
	if (ret) {
		atomic_set(&s->opened, 0);
		return ret;
	}
	file->private_data = s;
	return 0;
}

static int rpsnd_release(struct inode *inode, struct file *file)
{
	struct rpsnd *s = file->private_data;

	mutex_lock(&s->lock);
	rpsnd_free_all(s);
	mutex_unlock(&s->lock);
	atomic_set(&s->opened, 0);
	return 0;
}

static long rpsnd_ioctl(struct file *file, unsigned int cmd, unsigned long arg)
{
	struct rpsnd *s = file->private_data;
	void __user *uarg = (void __user *)arg;
	int ret = 0;

	if (mutex_lock_interruptible(&s->lock))
		return -ERESTARTSYS;

	switch (cmd) {
	case RP_SND_INFO: {
		struct rp_snd_info info;

		rpsnd_sync(s);
		info.rate_hz = readl(s->io + RPIO_SND_RATE);
		info.master_vol = readl(s->io + RPIO_SND_MASTER);
		info.active = readl(s->io + RPIO_SND_ACTIVE);
		info.music_pos = readl(s->io + RPIO_SND_MUSIC_POS);
		info.underruns = readl(s->io + RPIO_SND_UNDERRUNS);
		info.max_samples = RP_SND_MAX_SAMPLES;
		if (copy_to_user(uarg, &info, sizeof(info)))
			ret = -EFAULT;
		break;
	}

	case RP_SND_RESET:
		ret = rpsnd_send(s, CMD_RESET, 0, 0, 0);
		if (!ret) {
			int i;

			for (i = 0; i < RP_SND_NUM_PCM; i++)
				s->chan_slot[i] = -1;
			s->sustained_voices = 0;
			if (s->stream_buf || s->stream_state != RPSND_STREAM_IDLE) {
				ret = rpsnd_sync(s);
				if (!ret)
					rpsnd_stream_reset_local(s);
				else if (s->stream_buf)
					s->stream_state = RPSND_STREAM_UNCERTAIN;
			}
		}
		break;

	case RP_SND_SET_MASTER: {
		u32 vol;

		if (copy_from_user(&vol, uarg, sizeof(vol))) {
			ret = -EFAULT;
			break;
		}
		if (vol > 255)
			vol = 255;
		writel(vol, s->io + RPIO_SND_MASTER);
		break;
	}

	case RP_SND_VOICE: {
		struct rp_snd_voice v;

		if (copy_from_user(&v, uarg, sizeof(v))) {
			ret = -EFAULT;
			break;
		}
		if (v.ch >= RP_SND_NUM_VOICES || v.wave > RP_SND_WAVE_NOISE) {
			ret = -EINVAL;
			break;
		}
		if (v.wave != RP_SND_WAVE_OFF && v.dur_ms == 0)
			s->sustained_voices |= (1u << v.ch);
		else
			s->sustained_voices &= ~(1u << v.ch);
		ret = rpsnd_send(s,
			CMD_VOICE | ((u32)v.ch << 8) | ((u32)v.wave << 16),
			v.freq_q8,
			(u32)v.vol_l | ((u32)v.vol_r << 8) | ((u32)v.dur_ms << 16),
			(u32)(u16)v.slide_q8 | ((u32)v.decay_ms << 16));
		break;
	}

	case RP_SND_OPL_WRITE: {
		struct rp_snd_opl_writes ow;
		u32 i;

		if (copy_from_user(&ow, uarg, sizeof(ow))) {
			ret = -EFAULT;
			break;
		}
		if (ow.count == 0 || ow.count > 16) {
			ret = -EINVAL;
			break;
		}
		s->used_opl = true;
		for (i = 0; i < ow.count && !ret; i += 4) {
			u32 n = min_t(u32, 4, ow.count - i);
			u32 w0 = CMD_OPL_WRITE | (n << 8)
				| ((u32)ow.regs[i].reg << 16)
				| ((u32)ow.regs[i].val << 24);
			u32 w1 = 0, w2 = 0;

			if (n > 1)
				w1 |= (u32)ow.regs[i + 1].reg | ((u32)ow.regs[i + 1].val << 8);
			if (n > 2)
				w1 |= ((u32)ow.regs[i + 2].reg << 16) | ((u32)ow.regs[i + 2].val << 24);
			if (n > 3)
				w2 |= (u32)ow.regs[i + 3].reg | ((u32)ow.regs[i + 3].val << 8);
			ret = rpsnd_send(s, w0, w1, w2, 0);
		}
		break;
	}

	case RP_SND_OPL_MUSIC_PLAY: {
		struct rp_snd_music m;
		void *buf;

		if (copy_from_user(&m, uarg, sizeof(m))) {
			ret = -EFAULT;
			break;
		}
		if (m.len < 4 || m.len > MAX_MUSIC_LEN || (m.len & 3) ||
		    m.start_off >= m.len || (m.start_off & 3)) {
			ret = -EINVAL;
			break;
		}
		buf = kmalloc(m.len, GFP_KERNEL);
		if (!buf) {
			ret = -ENOMEM;
			break;
		}
		if (copy_from_user(buf, (void __user *)(unsigned long)m.data_ptr, m.len)) {
			kfree(buf);
			ret = -EFAULT;
			break;
		}
		dsb(sy);
		ret = rpsnd_send(s, CMD_OPL_MUSIC, 0, 0, 0);
		if (!ret)
			ret = rpsnd_sync(s);
		if (ret) {
			kfree(buf);
			break;
		}
		kfree(s->music_buf);
		s->music_buf = buf;
		s->used_opl = true;
		ret = rpsnd_send(s,
			CMD_OPL_MUSIC | (1u << 8),
			(u32)(unsigned long)buf,
			m.len,
			(u32)m.start_off | ((u32)m.rate_hz << 16));
		break;
	}

	case RP_SND_OPL_MUSIC_CTL: {
		struct rp_snd_music_ctl mc;

		if (copy_from_user(&mc, uarg, sizeof(mc))) {
			ret = -EFAULT;
			break;
		}
		if (mc.op == RP_SND_MUSIC_STOP)
			ret = rpsnd_send(s, CMD_OPL_MUSIC, 0, 0, 0);
		else if (mc.op == RP_SND_MUSIC_FADE)
			ret = rpsnd_send(s, CMD_OPL_MUSIC | (2u << 8), mc.arg, 0, 0);
		else if (mc.op == RP_SND_MUSIC_VOL)
			ret = rpsnd_send(s, CMD_OPL_MUSIC | (3u << 8), min_t(u32, mc.arg, 255), 0, 0);
		else
			ret = -EINVAL;
		break;
	}

	case RP_SND_OPL_SFX_PLAY: {
		struct rp_snd_opl_sfx sx;
		u8 *buf;

		if (copy_from_user(&sx, uarg, sizeof(sx))) {
			ret = -EFAULT;
			break;
		}
		if (sx.len == 0 || sx.len > MAX_SFX_LEN) {
			ret = -EINVAL;
			break;
		}
		buf = kmalloc(12 + sx.len, GFP_KERNEL);
		if (!buf) {
			ret = -ENOMEM;
			break;
		}
		memcpy(buf, sx.inst, 11);
		buf[11] = sx.block;
		if (copy_from_user(buf + 12, (void __user *)(unsigned long)sx.data_ptr, sx.len)) {
			kfree(buf);
			ret = -EFAULT;
			break;
		}
		dsb(sy);
		ret = rpsnd_send(s, CMD_OPL_SFX, 0, 0, 0);
		if (!ret)
			ret = rpsnd_sync(s);
		if (ret) {
			kfree(buf);
			break;
		}
		kfree(s->sfx_buf);
		s->sfx_buf = buf;
		s->used_opl = true;
		ret = rpsnd_send(s,
			CMD_OPL_SFX | (1u << 8),
			(u32)(unsigned long)buf,
			sx.len,
			(u32)sx.vol_l | ((u32)sx.vol_r << 8));
		break;
	}

	case RP_SND_OPL_SFX_STOP:
		ret = rpsnd_send(s, CMD_OPL_SFX, 0, 0, 0);
		break;

	case RP_SND_PCSPK_PLAY: {
		struct rp_snd_pcspk pc;
		void *buf;

		if (copy_from_user(&pc, uarg, sizeof(pc))) {
			ret = -EFAULT;
			break;
		}
		if (pc.len == 0 || pc.len > MAX_SFX_LEN) {
			ret = -EINVAL;
			break;
		}
		buf = kmalloc(pc.len, GFP_KERNEL);
		if (!buf) {
			ret = -ENOMEM;
			break;
		}
		if (copy_from_user(buf, (void __user *)(unsigned long)pc.data_ptr, pc.len)) {
			kfree(buf);
			ret = -EFAULT;
			break;
		}
		dsb(sy);
		ret = rpsnd_send(s, CMD_PCSPK_SEQ, 0, 0, 0);
		if (!ret)
			ret = rpsnd_sync(s);
		if (ret) {
			kfree(buf);
			break;
		}
		kfree(s->pcspk_buf);
		s->pcspk_buf = buf;
		ret = rpsnd_send(s,
			CMD_PCSPK_SEQ | (1u << 8),
			(u32)(unsigned long)buf,
			pc.len,
			min_t(u32, pc.vol, 255));
		break;
	}

	case RP_SND_PCSPK_STOP:
		ret = rpsnd_send(s, CMD_PCSPK_SEQ, 0, 0, 0);
		break;

	case RP_SND_SAMPLE_LOAD: {
		struct rp_snd_sample_load sl;
		void *buf;
		u32 old_len;

		if (copy_from_user(&sl, uarg, sizeof(sl))) {
			ret = -EFAULT;
			break;
		}
		if (sl.id >= RP_SND_MAX_SAMPLES || sl.len == 0 || sl.len > MAX_SAMPLE_LEN ||
		    sl.rate_hz == 0 || sl.fmt > RP_SND_FMT_S16_STEREO ||
		    (sl.fmt == RP_SND_FMT_S16_MONO && (sl.len < 2 || (sl.len & 1))) ||
		    (sl.fmt == RP_SND_FMT_S16_STEREO && (sl.len < 4 || (sl.len & 3)))) {
			ret = -EINVAL;
			break;
		}
		old_len = s->samples[sl.id].len;
		if (s->sample_bytes - old_len + sl.len > MAX_SAMPLE_POOL) {
			ret = -ENOSPC;
			break;
		}
		buf = kmalloc(sl.len, GFP_KERNEL);
		if (!buf) {
			ret = -ENOMEM;
			break;
		}
		if (copy_from_user(buf, (void __user *)(unsigned long)sl.data_ptr, sl.len)) {
			kfree(buf);
			ret = -EFAULT;
			break;
		}
		dsb(sy);
		ret = rpsnd_free_slot(s, sl.id);
		if (ret) {
			kfree(buf);
			break;
		}
		s->samples[sl.id].data = buf;
		s->samples[sl.id].len = sl.len;
		s->samples[sl.id].rate_hz = sl.rate_hz;
		s->samples[sl.id].fmt = sl.fmt;
		s->sample_bytes += sl.len;
		break;
	}

	case RP_SND_SAMPLE_FREE: {
		u32 id;

		if (copy_from_user(&id, uarg, sizeof(id))) {
			ret = -EFAULT;
			break;
		}
		if (id == 0xffffffffu) {
			u32 i;

			ret = rpsnd_send(s, CMD_PCM_CTL | (0xffu << 8), 0, 0, 0);
			if (!ret)
				ret = rpsnd_sync(s);
			if (ret)
				break;
			for (i = 0; i < RP_SND_MAX_SAMPLES; i++) {
				kfree(s->samples[i].data);
				s->samples[i].data = NULL;
				s->samples[i].len = 0;
			}
			s->sample_bytes = 0;
			for (i = 0; i < RP_SND_NUM_PCM; i++)
				s->chan_slot[i] = -1;
		} else if (id < RP_SND_MAX_SAMPLES) {
			ret = rpsnd_free_slot(s, id);
		} else {
			ret = -EINVAL;
		}
		break;
	}

	case RP_SND_PCM_PLAY: {
		struct rp_snd_pcm_play p;
		struct rpsnd_sample *smp;
		u8 ch;

		if (copy_from_user(&p, uarg, sizeof(p))) {
			ret = -EFAULT;
			break;
		}
		if (p.id >= RP_SND_MAX_SAMPLES || !s->samples[p.id].data) {
			ret = -EINVAL;
			break;
		}
		if (p.ch == RP_SND_CH_AUTO) {
			u32 act;
			int i;

			/* Ensure RPIO_SND_ACTIVE reflects recently queued plays */
			ret = rpsnd_sync(s);
			if (ret)
				break;
			act = readl(s->io + RPIO_SND_ACTIVE);
			ch = RP_SND_CH_AUTO;
			/* Prefer free channels in 2..7 first, then 0..1 */
			for (i = 2; i < RP_SND_NUM_PCM; i++) {
				if (!(act & (1u << i))) {
					ch = (u8)i;
					break;
				}
			}
			if (ch == RP_SND_CH_AUTO) {
				for (i = 0; i < 2; i++) {
					if (!(act & (1u << i))) {
						ch = (u8)i;
						break;
					}
				}
			}
			if (ch == RP_SND_CH_AUTO) {
				ch = 2 + (s->next_auto_ch % (RP_SND_NUM_PCM - 2));
				s->next_auto_ch++;
			}
			p.ch = ch;
		} else if (p.ch >= RP_SND_NUM_PCM) {
			ret = -EINVAL;
			break;
		} else {
			ch = p.ch;
		}

		smp = &s->samples[p.id];
		ret = rpsnd_send(s,
			CMD_PCM_PLAY | ((u32)ch << 8) | ((u32)smp->fmt << 16)
				| ((u32)(p.flags & RP_SND_PCM_LOOP) << 24),
			(u32)(unsigned long)smp->data,
			smp->len,
			(u32)smp->rate_hz | ((u32)p.vol_l << 16) | ((u32)p.vol_r << 24));
		if (!ret) {
			s->chan_slot[ch] = (int)p.id;
			if (copy_to_user(uarg, &p, sizeof(p)))
				ret = -EFAULT;
		}
		break;
	}

	case RP_SND_PCM_CTL: {
		struct rp_snd_pcm_ctl c;

		if (copy_from_user(&c, uarg, sizeof(c))) {
			ret = -EFAULT;
			break;
		}
		if (c.op == RP_SND_PCM_STOP) {
			if (c.ch == 0xff) {
				ret = rpsnd_send(s, CMD_PCM_CTL | (0xffu << 8), 0, 0, 0);
				if (!ret) {
					int i;

					for (i = 0; i < RP_SND_NUM_PCM; i++)
						s->chan_slot[i] = -1;
				}
			} else if (c.ch < RP_SND_NUM_PCM) {
				ret = rpsnd_send(s, CMD_PCM_CTL | ((u32)c.ch << 8), 0, 0, 0);
				if (!ret)
					s->chan_slot[c.ch] = -1;
			} else {
				ret = -EINVAL;
			}
		} else if (c.op == RP_SND_PCM_VOL && c.ch < RP_SND_NUM_PCM) {
			ret = rpsnd_send(s,
				CMD_PCM_CTL | ((u32)c.ch << 8) | (1u << 16),
				(u32)c.vol_l | ((u32)c.vol_r << 8), 0, 0);
		} else {
			ret = -EINVAL;
		}
		break;
	}

	case RP_SND_STREAM_START: {
		struct rp_snd_stream_start st;
		void *buf;
		u32 cap, out_rate, min_frames;

		if (!s->has_stream) {
			ret = -EOPNOTSUPP;
			break;
		}
		if (copy_from_user(&st, uarg, sizeof(st))) {
			ret = -EFAULT;
			break;
		}
		if (st.rate_hz == 0) {
			ret = -EINVAL;
			break;
		}
		out_rate = readl(s->io + RPIO_SND_RATE);
		if (!out_rate)
			out_rate = 32000;
		/* Startup fills 2 x 256-sample DMA halves synchronously before
		 * DMA advances, plus interpolation/anti-alias lookahead. */
		min_frames = DIV_ROUND_UP_ULL((u64)512 * st.rate_hz, out_rate) + 2;
		min_frames = max_t(u32, MIN_STREAM_FRAMES, roundup_pow_of_two(min_frames));
		cap = st.buf_frames ? clamp_t(u32, st.buf_frames, min_frames, MAX_STREAM_FRAMES)
				    : max_t(u32, DEFAULT_STREAM_FRAMES, min_frames);
		cap = roundup_pow_of_two(cap);
		if (cap > MAX_STREAM_FRAMES)
			cap = MAX_STREAM_FRAMES;

		ret = rpsnd_stream_stop(s);
		if (ret)
			break;
		buf = kmalloc(cap * 4, GFP_KERNEL);
		if (!buf) {
			ret = -ENOMEM;
			break;
		}
		writel(0, s->io + RPIO_SND_STREAM_WR);
		dsb(sy);
		ret = rpsnd_send(s,
			CMD_PCM_STREAM | (1u << 8),
			(u32)(unsigned long)buf,
			cap,
			(u32)st.rate_hz | ((u32)st.vol_l << 16) | ((u32)st.vol_r << 24));
		if (ret) {
			kfree(buf);
			break;
		}
		/* Once START is enqueued, core 1 may install `buf` at any time;
		 * retain ownership until a synced STOP/RESET even if sync times out. */
		s->stream_buf = buf;
		s->stream_cap = cap;
		s->stream_wr = 0;
		s->stream_state = RPSND_STREAM_UNCERTAIN;
		ret = rpsnd_sync(s);
		if (ret)
			break;
		s->stream_state = RPSND_STREAM_ACTIVE;
		st.buf_frames = cap;
		if (copy_to_user(uarg, &st, sizeof(st))) {
			rpsnd_stream_stop(s);
			ret = -EFAULT;
		}
		break;
	}

	case RP_SND_STREAM_WRITE: {
		struct rp_snd_stream_write w;
		u32 space, queued, to_copy;

		if (!s->has_stream) {
			ret = -EOPNOTSUPP;
			break;
		}
		if (copy_from_user(&w, uarg, sizeof(w))) {
			ret = -EFAULT;
			break;
		}
		if (s->stream_state == RPSND_STREAM_EOF) {
			ret = -EPIPE;
			break;
		}
		if (s->stream_state != RPSND_STREAM_ACTIVE || !s->stream_buf || !s->stream_cap) {
			ret = -EINVAL;
			break;
		}
		rpsnd_stream_query(s, &space, &queued, NULL);
		to_copy = min(w.frames, space);
		if (to_copy > 0) {
			u32 mask = s->stream_cap - 1;
			u32 idx = s->stream_wr & mask;
			u32 first = min(to_copy, s->stream_cap - idx);
			u32 second = to_copy - first;
			const u8 __user *src = (const u8 __user *)(unsigned long)w.data_ptr;

			if (copy_from_user((u8 *)s->stream_buf + idx * 4, src, first * 4)) {
				ret = -EFAULT;
				break;
			}
			if (second > 0 &&
			    copy_from_user(s->stream_buf, src + first * 4, second * 4)) {
				ret = -EFAULT;
				break;
			}
		}
		w.frames = to_copy;
		w.space = space - to_copy;
		w.queued = queued + to_copy;
		/* Copy out before publishing WR so a copy_to_user fault never
		 * commits frames that a caller retry might duplicate. */
		if (copy_to_user(uarg, &w, sizeof(w))) {
			ret = -EFAULT;
			break;
		}
		if (to_copy > 0) {
			dsb(sy);
			s->stream_wr += to_copy;
			writel(s->stream_wr, s->io + RPIO_SND_STREAM_WR);
			dsb(sy);
			rpio_ring_core1(RPIO_BELL1_SND);
		}
		break;
	}

	case RP_SND_STREAM_CTL: {
		struct rp_snd_stream_ctl c;

		if (!s->has_stream) {
			ret = -EOPNOTSUPP;
			break;
		}
		if (copy_from_user(&c, uarg, sizeof(c))) {
			ret = -EFAULT;
			break;
		}
		switch (c.op) {
		case RP_SND_STREAM_STOP:
			ret = rpsnd_stream_stop(s);
			break;
		case RP_SND_STREAM_PAUSE:
			if (s->stream_state != RPSND_STREAM_ACTIVE &&
			    s->stream_state != RPSND_STREAM_EOF) {
				ret = (s->stream_state == RPSND_STREAM_UNCERTAIN) ? -EIO : -EINVAL;
				break;
			}
			ret = rpsnd_send(s, CMD_PCM_STREAM | (2u << 8), 0, 0, 0);
			break;
		case RP_SND_STREAM_RESUME:
			if (s->stream_state != RPSND_STREAM_ACTIVE &&
			    s->stream_state != RPSND_STREAM_EOF) {
				ret = (s->stream_state == RPSND_STREAM_UNCERTAIN) ? -EIO : -EINVAL;
				break;
			}
			ret = rpsnd_send(s, CMD_PCM_STREAM | (3u << 8), 0, 0, 0);
			break;
		case RP_SND_STREAM_VOL:
			if (s->stream_state != RPSND_STREAM_ACTIVE &&
			    s->stream_state != RPSND_STREAM_EOF) {
				ret = (s->stream_state == RPSND_STREAM_UNCERTAIN) ? -EIO : -EINVAL;
				break;
			}
			ret = rpsnd_send(s, CMD_PCM_STREAM | (4u << 8),
					 (u32)c.vol_l | ((u32)c.vol_r << 8), 0, 0);
			break;
		case RP_SND_STREAM_EOF:
			if (s->stream_state == RPSND_STREAM_EOF) {
				ret = rpsnd_sync(s);
				break;
			}
			if (s->stream_state != RPSND_STREAM_ACTIVE) {
				ret = (s->stream_state == RPSND_STREAM_UNCERTAIN) ? -EIO : -EINVAL;
				break;
			}
			dsb(sy);
			ret = rpsnd_send(s, CMD_PCM_STREAM | (5u << 8), s->stream_wr, 0, 0);
			if (!ret) {
				s->stream_state = RPSND_STREAM_EOF;
				ret = rpsnd_sync(s);
			}
			break;
		case RP_SND_STREAM_STATUS:
			if (s->stream_state == RPSND_STREAM_UNCERTAIN)
				ret = -EIO;
			break;
		default:
			ret = -EINVAL;
			break;
		}
		if (!ret) {
			rpsnd_stream_query(s, &c.space, &c.queued, &c.active);
			if (copy_to_user(uarg, &c, sizeof(c)))
				ret = -EFAULT;
		}
		break;
	}

	default:
		ret = -ENOTTY;
		break;
	}

	mutex_unlock(&s->lock);
	return ret;
}

/*
 * Shell convenience:
 *   echo "tone 440 250" > /dev/sound
 *   echo "tone 880 150 square 200" > /dev/sound
 *   echo "vol 80" > /dev/sound
 *   echo "stop" > /dev/sound
 */
static ssize_t rpsnd_write(struct file *file, const char __user *ubuf,
			   size_t len, loff_t *ppos)
{
	struct rpsnd *s = file->private_data;
	char kbuf[96];
	char *p, *tok;
	size_t n = min_t(size_t, len, sizeof(kbuf) - 1);
	int ret = 0;

	if (copy_from_user(kbuf, ubuf, n))
		return -EFAULT;
	kbuf[n] = '\0';
	p = strim(kbuf);
	if (!*p)
		return len;

	if (mutex_lock_interruptible(&s->lock))
		return -ERESTARTSYS;

	tok = strsep(&p, " \t\n\r");
	if (p)
		p = skip_spaces(p);
	if (!strcmp(tok, "stop")) {
		ret = rpsnd_send(s, CMD_RESET, 0, 0, 0);
		if (!ret) {
			int i;

			s->sustained_voices = 0;
			for (i = 0; i < ARRAY_SIZE(s->chan_slot); i++)
				s->chan_slot[i] = -1;
			if (s->stream_buf || s->stream_state != RPSND_STREAM_IDLE) {
				ret = rpsnd_sync(s);
				if (!ret)
					rpsnd_stream_reset_local(s);
				else if (s->stream_buf)
					s->stream_state = RPSND_STREAM_UNCERTAIN;
			}
		}
	} else if (!strcmp(tok, "vol")) {
		unsigned int vol = 64;

		if (p && *p && !kstrtouint(p, 10, &vol))
			writel(min_t(u32, vol, 255), s->io + RPIO_SND_MASTER);
		else
			ret = -EINVAL;
	} else if (!strcmp(tok, "tone")) {
		unsigned int freq = 440, dur = 200, vol = 200;
		u8 wave = RP_SND_WAVE_SINE;
		char *a;

		a = (p && *p) ? strsep(&p, " \t\n\r") : NULL;
		if (!a || kstrtouint(a, 10, &freq)) {
			ret = -EINVAL;
		} else {
			if (p)
				p = skip_spaces(p);
			if (p && *p) {
				a = strsep(&p, " \t\n\r");
				if (a && *a && kstrtouint(a, 10, &dur))
					ret = -EINVAL;
			}
			if (!ret && p)
				p = skip_spaces(p);
			if (!ret && p && *p) {
				a = strsep(&p, " \t\n\r");
				if (!strcmp(a, "sine"))
					wave = RP_SND_WAVE_SINE;
				else if (!strcmp(a, "square"))
					wave = RP_SND_WAVE_SQUARE;
				else if (!strcmp(a, "tri"))
					wave = RP_SND_WAVE_TRIANGLE;
				else if (!strcmp(a, "saw"))
					wave = RP_SND_WAVE_SAW;
				else if (!strcmp(a, "noise"))
					wave = RP_SND_WAVE_NOISE;
				else
					ret = -EINVAL;
			}
			if (!ret && p)
				p = skip_spaces(p);
			if (!ret && p && *p) {
				a = strsep(&p, " \t\n\r");
				if (a && *a && kstrtouint(a, 10, &vol))
					ret = -EINVAL;
			}
			if (!ret) {
				if (freq > 16000)
					freq = 16000;
				if (dur == 0)
					dur = 200;
				if (dur > 10000)
					dur = 10000;
				if (vol > 255)
					vol = 255;
				ret = rpsnd_send(s,
					CMD_VOICE | ((u32)wave << 16),
					freq << 8,
					vol | (vol << 8) | (dur << 16),
					0);
			}
		}
	} else {
		ret = -EINVAL;
	}

	mutex_unlock(&s->lock);
	return ret ? ret : (ssize_t)len;
}

static const struct file_operations rpsnd_fops = {
	.owner = THIS_MODULE,
	.open = rpsnd_open,
	.release = rpsnd_release,
	.write = rpsnd_write,
	.unlocked_ioctl = rpsnd_ioctl,
};

static int rpsnd_probe(struct platform_device *pdev)
{
	struct resource *res = platform_get_resource(pdev, IORESOURCE_MEM, 0);
	struct rpsnd *s;
	u32 ready;
	int i, ret;

	if (!res)
		return -EINVAL;
	s = devm_kzalloc(&pdev->dev, sizeof(*s), GFP_KERNEL);
	if (!s)
		return -ENOMEM;
	s->io = devm_ioremap(&pdev->dev, res->start, resource_size(res));
	if (!s->io)
		return -ENOMEM;
	ready = readl(s->io + RPIO_SND_READY);
	if (readl(s->io) != RPIO_MAGIC || !ready)
		return -ENODEV;
	s->has_stream = (ready & RPIO_SND_CAP_STREAM) != 0;

	mutex_init(&s->lock);
	atomic_set(&s->opened, 0);
	for (i = 0; i < RP_SND_NUM_PCM; i++)
		s->chan_slot[i] = -1;

	s->misc.minor = MISC_DYNAMIC_MINOR;
	s->misc.name = "sound";
	s->misc.fops = &rpsnd_fops;
	s->misc.mode = 0666;
	g_snd = s;
	ret = misc_register(&s->misc);
	if (ret) {
		g_snd = NULL;
		return ret;
	}
	dev_info(&pdev->dev, "I2S synth & mixer through core 1 (%u Hz, /dev/sound%s)\n",
		 readl(s->io + RPIO_SND_RATE),
		 s->has_stream ? ", pcm-stream" : "");
	return 0;
}

static const struct of_device_id rpsnd_of_match[] = {
	{ .compatible = "raspberrypi,rp2350-sound" },
	{ }
};

static struct platform_driver rpsnd_driver = {
	.probe = rpsnd_probe,
	.driver = {
		.name = "rp2350-sound",
		.of_match_table = rpsnd_of_match,
		.suppress_bind_attrs = true,
	},
};
builtin_platform_driver(rpsnd_driver);
