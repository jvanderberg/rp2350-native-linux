/* SPDX-License-Identifier: GPL-2.0-only WITH Linux-syscall-note */
/*
 * /dev/sound (rp2350-sound.c): core-1 I2S audio synthesizer and mixer.
 *
 * Core 1 synthesizes and mixes three engines into a 32 kHz 16-bit stereo I2S
 * stream on PIO2 + DMA ch 6:
 *   1. 8 waveform/tone voices (square, sine, triangle, saw, LFSR noise)
 *   2. 9-channel YM3812 (OPL2) FM synth + 700 Hz IMF music & 140 Hz AdLib SFX
 *   3. 8-channel resampling PCM mixer (U8 mono, S16 mono/stereo)
 *
 * One process at a time owns /dev/sound (EBUSY on a second open). Closing it
 * stops any buffered playback/music/sustained voices and frees uploaded clips.
 *
 * Shell convenience: write() accepts one text command per write:
 *   "tone <freq_hz> [dur_ms] [sine|square|tri|saw|noise] [vol]"
 *   "vol <0-255>"
 *   "stop"
 *
 * Fixed-width fields: identical layout in kernel and 32-bit user space (tcc/gcc).
 */
#ifndef RP2350_SOUND_H
#define RP2350_SOUND_H

#ifdef __KERNEL__
#include <linux/types.h>
#include <linux/ioctl.h>
#else
#include <stdint.h>
#include <sys/ioctl.h>
typedef uint8_t  __u8;
typedef uint16_t __u16;
typedef int16_t  __s16;
typedef uint32_t __u32;
#endif

#define RP_SND_NUM_VOICES	8
#define RP_SND_NUM_PCM		8
#define RP_SND_MAX_SAMPLES	64

/* Waveform types for RP_SND_VOICE */
#define RP_SND_WAVE_OFF		0
#define RP_SND_WAVE_SQUARE	1
#define RP_SND_WAVE_SINE	2
#define RP_SND_WAVE_TRIANGLE	3
#define RP_SND_WAVE_SAW		4
#define RP_SND_WAVE_NOISE	5

/* PCM sample formats for RP_SND_SAMPLE_LOAD */
#define RP_SND_FMT_U8_MONO	0	/* unsigned 8-bit mono (Wolf3D SoundBlaster) */
#define RP_SND_FMT_S16_MONO	1	/* signed 16-bit LE mono */
#define RP_SND_FMT_S16_STEREO	2	/* signed 16-bit LE interleaved L,R */

/* Active bitmask bits in rp_snd_info.active */
#define RP_SND_ACT_PCM_MASK	0x000000ffu	/* bits 0..7: PCM channels */
#define RP_SND_ACT_MUSIC	(1u << 8)	/* OPL2 IMF music playing */
#define RP_SND_ACT_OPL_SFX	(1u << 9)	/* OPL2 AdLib SFX playing */
#define RP_SND_ACT_PCSPK	(1u << 10)	/* PC Speaker sequence playing */
#define RP_SND_ACT_STREAM	(1u << 11)	/* continuous PCM stream active */
#define RP_SND_ACT_VOICE_SHIFT	16		/* bits 16..23: tone voices */

struct rp_snd_info {
	__u32 rate_hz;		/* output sample rate (32000) */
	__u32 master_vol;	/* 0..255 */
	__u32 active;		/* RP_SND_ACT_* bitmask */
	__u32 music_pos;	/* current IMF byte offset */
	__u32 underruns;	/* DMA half-buffer slips */
	__u32 max_samples;	/* RP_SND_MAX_SAMPLES */
};

struct rp_snd_voice {
	__u8  ch;		/* 0..7 */
	__u8  wave;		/* RP_SND_WAVE_* */
	__u8  vol_l;		/* 0..255 */
	__u8  vol_r;		/* 0..255 */
	__u32 freq_q8;		/* frequency in 1/256 Hz (e.g. 440 << 8) */
	__u16 dur_ms;		/* 0 = sustain until stopped */
	__s16 slide_q8;		/* frequency delta per ms in 1/256 Hz */
	__u16 decay_ms;		/* linear fade-out duration, 0 = none */
	__u16 pad;
};

struct rp_snd_opl_reg {
	__u8 reg;
	__u8 val;
};

struct rp_snd_opl_writes {
	__u32 count;		/* 1..16 */
	struct rp_snd_opl_reg regs[16];
};

struct rp_snd_music {
	__u32 data_ptr;		/* user pointer to raw IMF (reg, val, delay_le16) quads */
	__u32 len;		/* byte length (<= 65536) */
	__u16 start_off;	/* byte offset to start/continue from */
	__u16 rate_hz;		/* tick rate (0 -> 700 Hz for Wolf3D) */
};

#define RP_SND_MUSIC_STOP	0
#define RP_SND_MUSIC_FADE	1	/* arg = fade duration in ms */
#define RP_SND_MUSIC_VOL	2	/* arg = 0..255 */

struct rp_snd_music_ctl {
	__u32 op;
	__u32 arg;
};

struct rp_snd_opl_sfx {
	__u8  inst[11];		/* mChar, cChar, mScale, cScale, mAttack, cAttack,
				 * mSus, cSus, mWave, cWave, nConn */
	__u8  block;		/* octave 0..7 */
	__u8  vol_l;		/* 0..255 */
	__u8  vol_r;		/* 0..255 */
	__u16 pad;
	__u32 data_ptr;		/* user pointer to 140 Hz pitch bytes */
	__u32 len;		/* byte length (<= 16384) */
};

struct rp_snd_pcspk {
	__u32 data_ptr;		/* user pointer to 140 Hz PC Speaker bytes */
	__u32 len;		/* byte length (<= 16384) */
	__u32 vol;		/* 0..255 */
};

struct rp_snd_sample_load {
	__u32 id;		/* slot 0..63 */
	__u32 data_ptr;		/* user pointer to PCM bytes */
	__u32 len;		/* byte length (<= 65536) */
	__u16 rate_hz;		/* sample rate (e.g. 7000 for Wolf3D) */
	__u8  fmt;		/* RP_SND_FMT_* */
	__u8  pad;
};

#define RP_SND_CH_AUTO		0xff
#define RP_SND_PCM_LOOP		1

struct rp_snd_pcm_play {
	__u8  ch;		/* 0..7 or RP_SND_CH_AUTO (updated on return) */
	__u8  vol_l;		/* 0..255 */
	__u8  vol_r;		/* 0..255 */
	__u8  flags;		/* RP_SND_PCM_LOOP */
	__u32 id;		/* uploaded sample slot 0..63 */
};

#define RP_SND_PCM_STOP		0	/* ch = 0..7 or 0xff (all) */
#define RP_SND_PCM_VOL		1	/* set vol_l / vol_r on ch */

struct rp_snd_pcm_ctl {
	__u8  ch;
	__u8  op;
	__u8  vol_l;
	__u8  vol_r;
};

/*
 * Continuous 16-bit LE stereo PCM stream ring buffer.
 * Requires matching core-1 firmware with stream support; returns -EOPNOTSUPP
 * on older boot stubs.
 */
struct rp_snd_stream_start {
	__u16 rate_hz;		/* input sample rate (e.g. 22050, 44100) */
	__u8  vol_l;		/* 0..255 */
	__u8  vol_r;		/* 0..255 */
	__u32 buf_frames;	/* requested frames (0 -> default; rounded up to
				 * a rate-safe power of 2 and returned here) */
};

struct rp_snd_stream_write {
	__u32 data_ptr;		/* user pointer to S16 LE interleaved stereo */
	__u32 frames;		/* in: frames to write; out: frames accepted */
	__u32 space;		/* out: remaining free stereo frames */
	__u32 queued;		/* out: stereo frames currently queued */
};

#define RP_SND_STREAM_STOP	0
#define RP_SND_STREAM_PAUSE	1
#define RP_SND_STREAM_RESUME	2
#define RP_SND_STREAM_VOL	3	/* set vol_l / vol_r */
#define RP_SND_STREAM_EOF	4	/* end of input; drain remaining frames.
					 * Subsequent STREAM_WRITE returns
					 * -EPIPE while EOF is latched (until
					 * STOP/RESET or a new STREAM_START). */
#define RP_SND_STREAM_STATUS	5	/* query space / queued / active */

struct rp_snd_stream_ctl {
	__u8  op;
	__u8  vol_l;
	__u8  vol_r;
	__u8  active;		/* out: 1 while stream is active / draining */
	__u32 space;		/* out: free stereo frames in ring */
	__u32 queued;		/* out: queued stereo frames in ring */
};

#define RP_SND_INFO		_IOR('S', 0x01, struct rp_snd_info)
#define RP_SND_RESET		_IO('S',  0x02)
#define RP_SND_SET_MASTER	_IOW('S', 0x03, __u32)
#define RP_SND_VOICE		_IOW('S', 0x04, struct rp_snd_voice)
#define RP_SND_OPL_WRITE	_IOW('S', 0x05, struct rp_snd_opl_writes)
#define RP_SND_OPL_MUSIC_PLAY	_IOW('S', 0x06, struct rp_snd_music)
#define RP_SND_OPL_MUSIC_CTL	_IOW('S', 0x07, struct rp_snd_music_ctl)
#define RP_SND_OPL_SFX_PLAY	_IOW('S', 0x08, struct rp_snd_opl_sfx)
#define RP_SND_OPL_SFX_STOP	_IO('S',  0x09)
#define RP_SND_PCSPK_PLAY	_IOW('S', 0x0a, struct rp_snd_pcspk)
#define RP_SND_PCSPK_STOP	_IO('S',  0x0b)
#define RP_SND_SAMPLE_LOAD	_IOW('S', 0x0c, struct rp_snd_sample_load)
#define RP_SND_SAMPLE_FREE	_IOW('S', 0x0d, __u32)
#define RP_SND_PCM_PLAY		_IOWR('S', 0x0e, struct rp_snd_pcm_play)
#define RP_SND_PCM_CTL		_IOW('S', 0x0f, struct rp_snd_pcm_ctl)
#define RP_SND_STREAM_START	_IOWR('S', 0x10, struct rp_snd_stream_start)
#define RP_SND_STREAM_WRITE	_IOWR('S', 0x11, struct rp_snd_stream_write)
#define RP_SND_STREAM_CTL	_IOWR('S', 0x12, struct rp_snd_stream_ctl)

#endif
