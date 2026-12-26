// SPDX-License-Identifier: MIT
//
// i_rpsound.c: Doom's sound effects and music through the board's
// /dev/sound (../lib/rp2350-sound.h), the I2S mixer and OPL2 synth on
// core 1. Without /dev/sound (I2S audio off in setup) the game is silent.
//
// - Sound effects: each is uploaded once as a clip (8-bit, at its own
//   rate) to one of the driver's 64 slots, the least recently used one
//   that isn't playing given up when they are full (or the driver's
//   512 KiB are); Doom's channels are the mixer's eight.
// - Music: each MUS lump is played through Doom's own OPL2 instruments
//   (GENMIDI) into a stream of register writes at 140 Hz (mus_opl.c),
//   which core 1 plays and loops.

#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <time.h>
#include <unistd.h>

#include "../lib/rp2350-sound.h"

#include "deh_str.h"
#include "doomtype.h"
#include "i_sound.h"
#include "m_misc.h"
#include "mus_opl.h"
#include "w_wad.h"
#include "z_zone.h"

// the SDL module's settings, kept in the config file (m_config.c)
int use_libsamplerate = 0;
float libsamplerate_scale = 0.65f;

void I_InitTimidityConfig(void)
{
}

static int snd_fd = -1;
static int music_fd_users;      // the sound and music modules share the file
static boolean use_prefix;

static int OpenSound(void)
{
    if (snd_fd < 0) {
        snd_fd = open("/dev/sound", O_RDWR | O_CLOEXEC);
        if (snd_fd < 0)
            return 0;
        ioctl(snd_fd, RP_SND_RESET);
    }
    music_fd_users++;
    return 1;
}

static void CloseSound(void)
{
    if (--music_fd_users == 0 && snd_fd >= 0) {
        close(snd_fd);
        snd_fd = -1;
    }
}

// ---------- sound effects ----------

#define SLOTS RP_SND_MAX_SAMPLES

static struct {
    sfxinfo_t *sfx;             // the sound in the slot, or NULL
    unsigned used;              // when it was last started
} slots[SLOTS];
static unsigned clock_starts;

// what each of Doom's channels (the mixer's) last started: its slot
static int channel_slot[RP_SND_NUM_PCM] = { -1, -1, -1, -1, -1, -1, -1, -1 };

// the mixer's playing channels, read at most every few milliseconds
static unsigned active;
static struct timespec active_at;

static unsigned Active(void)
{
    struct timespec t;
    struct rp_snd_info info;

    clock_gettime(CLOCK_MONOTONIC, &t);
    if ((t.tv_sec - active_at.tv_sec) * 1000000000L + (t.tv_nsec - active_at.tv_nsec) > 5000000L) {
        if (ioctl(snd_fd, RP_SND_INFO, &info) == 0)
            active = info.active;
        active_at = t;
    }
    return active;
}

static void GetSfxLumpName(sfxinfo_t *sfx, char *buf, size_t len)
{
    if (sfx->link != NULL)
        sfx = sfx->link;
    if (use_prefix)
        M_snprintf(buf, len, "ds%s", DEH_String(sfx->name));
    else
        M_StringCopy(buf, DEH_String(sfx->name), len);
}

static int RP_GetSfxLumpNum(sfxinfo_t *sfx)
{
    char name[9];

    GetSfxLumpName(sfx, name, sizeof name);
    return W_GetNumForName(name);
}

static boolean SlotPlaying(int s)
{
    unsigned a = Active();
    int c;

    for (c = 0; c < RP_SND_NUM_PCM; c++)
        if (channel_slot[c] == s && (a & (1u << c)))
            return true;
    return false;
}

// The least recently used sound that isn't playing given up: 1, or 0 if
// every one is playing.
static int Evict(void)
{
    int s, best = -1;
    __u32 id;

    for (s = 0; s < SLOTS; s++)
        if (slots[s].sfx != NULL && !SlotPlaying(s) && (best < 0 || slots[s].used < slots[best].used))
            best = s;
    if (best < 0)
        return 0;
    id = best;
    ioctl(snd_fd, RP_SND_SAMPLE_FREE, &id);
    slots[best].sfx = NULL;
    return 1;
}

// The slot holding sfx, uploading it if it isn't in one; or -1.
static int SlotFor(sfxinfo_t *sfx)
{
    struct rp_snd_sample_load sl;
    int s, lump, len, rate;
    byte *data;

    for (s = 0; s < SLOTS; s++)
        if (slots[s].sfx == sfx)
            return s;
    for (s = 0; s < SLOTS && slots[s].sfx != NULL; s++)
        ;
    if (s == SLOTS) {
        if (!Evict())
            return -1;
        for (s = 0; slots[s].sfx != NULL; s++)
            ;
    }

    // a DMX sound: format 3, the rate, the length, then the samples with
    // 16 bytes of padding at each end
    lump = sfx->lumpnum;
    data = W_CacheLumpNum(lump, PU_STATIC);
    len = W_LumpLength(lump);
    if (len < 8 || data[0] != 3 || data[1] != 0) {
        W_ReleaseLumpNum(lump);
        return -1;
    }
    rate = data[2] | data[3] << 8;
    len = data[4] | data[5] << 8 | data[6] << 16 | data[7] << 24;
    if (len > W_LumpLength(lump) - 8)
        len = W_LumpLength(lump) - 8;
    if (len <= 32 || rate == 0) {
        W_ReleaseLumpNum(lump);
        return -1;
    }
    if (len - 32 > 65536)
        len = 65536 + 32;
    memset(&sl, 0, sizeof sl);
    sl.id = s;
    sl.data_ptr = (__u32)(uintptr_t)(data + 8 + 16);
    sl.len = len - 32;
    sl.rate_hz = rate;
    sl.fmt = RP_SND_FMT_U8_MONO;
    // the driver's memory full (ENOSPC): give up sounds until it fits
    while (ioctl(snd_fd, RP_SND_SAMPLE_LOAD, &sl) != 0) {
        if (errno != ENOSPC || !Evict()) {
            s = -1;
            break;
        }
    }
    if (s >= 0)
        slots[s].sfx = sfx;
    W_ReleaseLumpNum(lump);
    return s;
}

static void Volumes(int vol, int sep, __u8 *l, __u8 *r)
{
    // vol 0-127, sep 0 (left) to 254 (right)
    if (vol < 0)
        vol = 0;
    if (vol > 127)
        vol = 127;
    if (sep < 0)
        sep = 0;
    if (sep > 254)
        sep = 254;
    *l = (__u8)((254 - sep) * vol / 127);
    *r = (__u8)(sep * vol / 127);
}

static int RP_StartSound(sfxinfo_t *sfx, int channel, int vol, int sep)
{
    struct rp_snd_pcm_play p;
    int s;

    if (snd_fd < 0 || channel < 0 || channel >= RP_SND_NUM_PCM)
        return -1;
    s = SlotFor(sfx);
    if (s < 0)
        return -1;
    slots[s].used = ++clock_starts;
    memset(&p, 0, sizeof p);
    p.ch = channel;
    Volumes(vol, sep, &p.vol_l, &p.vol_r);
    p.id = s;
    if (ioctl(snd_fd, RP_SND_PCM_PLAY, &p) != 0)
        return -1;
    channel_slot[channel] = s;
    active |= 1u << channel;
    return channel;
}

static void RP_StopSound(int channel)
{
    struct rp_snd_pcm_ctl c;

    if (snd_fd < 0 || channel < 0 || channel >= RP_SND_NUM_PCM)
        return;
    memset(&c, 0, sizeof c);
    c.ch = channel;
    c.op = RP_SND_PCM_STOP;
    ioctl(snd_fd, RP_SND_PCM_CTL, &c);
    active &= ~(1u << channel);
}

static boolean RP_SoundIsPlaying(int channel)
{
    if (snd_fd < 0 || channel < 0 || channel >= RP_SND_NUM_PCM)
        return false;
    return (Active() & (1u << channel)) != 0;
}

static void RP_UpdateSoundParams(int channel, int vol, int sep)
{
    struct rp_snd_pcm_ctl c;

    if (snd_fd < 0 || channel < 0 || channel >= RP_SND_NUM_PCM)
        return;
    memset(&c, 0, sizeof c);
    c.ch = channel;
    c.op = RP_SND_PCM_VOL;
    Volumes(vol, sep, &c.vol_l, &c.vol_r);
    ioctl(snd_fd, RP_SND_PCM_CTL, &c);
}

static void RP_UpdateSound(void)
{
}

static void RP_CacheSounds(sfxinfo_t *sounds, int num_sounds)
{
}

static boolean RP_InitSound(boolean use_sfx_prefix)
{
    use_prefix = use_sfx_prefix;
    if (!OpenSound()) {
        fprintf(stderr, "No /dev/sound (I2S audio is off in setup): no sound\n");
        return false;
    }
    return true;
}

static void RP_ShutdownSound(void)
{
    struct rp_snd_pcm_ctl c;

    if (snd_fd >= 0) {
        memset(&c, 0, sizeof c);
        c.ch = 0xff;            // all of them
        c.op = RP_SND_PCM_STOP;
        ioctl(snd_fd, RP_SND_PCM_CTL, &c);
    }
    CloseSound();
}

static snddevice_t sound_devices[] = {
    SNDDEVICE_SB, SNDDEVICE_PAS, SNDDEVICE_GUS, SNDDEVICE_WAVEBLASTER,
    SNDDEVICE_SOUNDCANVAS, SNDDEVICE_AWE32,
};

sound_module_t DG_sound_module = {
    sound_devices,
    arrlen(sound_devices),
    RP_InitSound,
    RP_ShutdownSound,
    RP_GetSfxLumpNum,
    RP_UpdateSound,
    RP_UpdateSoundParams,
    RP_StartSound,
    RP_StopSound,
    RP_SoundIsPlaying,
    RP_CacheSounds,
};

// ---------- music ----------

static int music_volume = 127;
static void *playing, *saved_song;
static boolean playing_looping, saved_looping;
static int music_paused;
static const unsigned char *genmidi;
static int genmidi_len;

// a song's IMF, and room after it for an end (RP_PlaySong)
#define SONG_MAX (65536 - TAIL_BYTES)
#define TAIL_BYTES (4 * (9 + 8))

struct song {
    unsigned char *imf;
    int len;
};

static boolean RP_InitMusic(void)
{
    int lump = W_CheckNumForName("GENMIDI");

    if (lump < 0 || !OpenSound())
        return false;
    genmidi = W_CacheLumpNum(lump, PU_STATIC);
    genmidi_len = W_LumpLength(lump);
    return true;
}

static void RP_StopSong(void)
{
    struct rp_snd_music_ctl c = { RP_SND_MUSIC_STOP, 0 };

    if (snd_fd >= 0)
        ioctl(snd_fd, RP_SND_OPL_MUSIC_CTL, &c);
    playing = NULL;
    music_paused = 0;
    saved_song = NULL;
}

static void RP_ShutdownMusic(void)
{
    RP_StopSong();
    CloseSound();
}

static void RP_SetMusicVolume(int volume)
{
    struct rp_snd_music_ctl c = { RP_SND_MUSIC_VOL, 0 };

    music_volume = volume;
    c.arg = volume * 255 / 127;
    if (snd_fd >= 0)
        ioctl(snd_fd, RP_SND_OPL_MUSIC_CTL, &c);
}

static void *RP_RegisterSong(void *data, int len)
{
    struct song *s = malloc(sizeof *s);
    unsigned char *imf, *room;

    if (s == NULL)
        return NULL;
    imf = MUS_ToIMF(data, len, genmidi, genmidi_len, SONG_MAX, &s->len);
    room = imf != NULL ? realloc(imf, s->len + TAIL_BYTES) : NULL;
    if (room == NULL) {
        free(imf);
        free(s);
        return NULL;
    }
    s->imf = room;
    return s;
}

static void RP_UnRegisterSong(void *handle)
{
    struct song *s = handle;

    if (s == NULL)
        return;
    if (playing == s)
        RP_StopSong();
    if (saved_song == s)
        saved_song = NULL;
    free(s->imf);
    free(s);
}

static void RP_PlaySong(void *handle, boolean looping)
{
    struct song *s = handle;
    struct rp_snd_music m;

    if (snd_fd < 0 || s == NULL)
        return;
    memset(&m, 0, sizeof m);
    m.data_ptr = (__u32)(uintptr_t)s->imf;
    m.len = s->len;
    m.rate_hz = MUS_IMF_RATE;
    // core 1 loops every song: one that shouldn't ends in silence, every
    // voice off and then eight waits of 65535 ticks (an hour at 140 Hz)
    if (!looping) {
        unsigned char *t = s->imf + s->len;
        int i;

        for (i = 0; i < 9 + 8; i++, t += 4) {
            t[0] = i < 9 ? 0xb0 + i : 0x00;
            t[1] = 0;
            t[2] = t[3] = i < 9 ? 0 : 0xff;
        }
        m.len += TAIL_BYTES;
    }
    if (ioctl(snd_fd, RP_SND_OPL_MUSIC_PLAY, &m) == 0) {
        playing = s;
        playing_looping = looping;
        saved_song = NULL;
        music_paused = 0;
    }
    RP_SetMusicVolume(music_volume);
}

static void RP_PauseMusic(void)
{
    struct rp_snd_music_ctl c = { RP_SND_MUSIC_VOL, 0 };

    music_paused = 1;
    if (snd_fd >= 0)
        ioctl(snd_fd, RP_SND_OPL_MUSIC_CTL, &c);
}

static void RP_ResumeMusic(void)
{
    music_paused = 0;
    if (saved_song != NULL) {
        struct song *s = saved_song;
        boolean loop = saved_looping;

        saved_song = NULL;
        RP_PlaySong(s, loop);
    } else {
        RP_SetMusicVolume(music_volume);
    }
}

void RP_SwitchSound(int active_vt)
{
    if (!active_vt) {
        struct rp_snd_pcm_ctl c;
        struct rp_snd_music_ctl mc = { RP_SND_MUSIC_STOP, 0 };

        if (snd_fd >= 0) {
            memset(&c, 0, sizeof c);
            c.ch = 0xff;
            c.op = RP_SND_PCM_STOP;
            ioctl(snd_fd, RP_SND_PCM_CTL, &c);
            active = 0;
            if (playing != NULL) {
                saved_song = playing;
                saved_looping = playing_looping;
            }
            // Stop the OPL2 IMF sequencer cleanly (silences all 9 channels
            // including ch 0 and lets core 1 idle I2S, without mutating the
            // global hardware master volume).
            ioctl(snd_fd, RP_SND_OPL_MUSIC_CTL, &mc);
        }
    } else if (saved_song != NULL && !music_paused) {
        struct song *s = saved_song;
        boolean loop = saved_looping;

        saved_song = NULL;
        RP_PlaySong(s, loop);
    }
}

static boolean RP_MusicIsPlaying(void)
{
    return playing != NULL;
}

static snddevice_t music_devices[] = {
    SNDDEVICE_ADLIB, SNDDEVICE_SB, SNDDEVICE_PAS, SNDDEVICE_GUS,
    SNDDEVICE_WAVEBLASTER, SNDDEVICE_SOUNDCANVAS, SNDDEVICE_AWE32,
};

music_module_t DG_music_module = {
    music_devices,
    arrlen(music_devices),
    RP_InitMusic,
    RP_ShutdownMusic,
    RP_SetMusicVolume,
    RP_PauseMusic,
    RP_ResumeMusic,
    RP_RegisterSong,
    RP_UnRegisterSong,
    RP_PlaySong,
    RP_StopSong,
    RP_MusicIsPlaying,
    NULL,
};
