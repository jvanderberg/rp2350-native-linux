// SPDX-License-Identifier: GPL-2.0-only
//
// ID_SD.C - Wolfenstein 3D sound manager over RP2350 /dev/sound.
//
// Replaces Wolf4SDL's SDL_mixer + DOSBox OPL backend with ioctls to
// /dev/sound (rp2350-sound.c), where core 1 synthesizes AdLib (YM3812)
// music & SFX, PC Speaker effects, and 8-channel 7 kHz digitized PCM
// samples in real time over I2S.
//
// When /dev/sound is absent (I2S not configured in BIOS), every sound
// mode falls back to off and playback calls are harmless no-ops.
//

#include "wl_def.h"
#include <fcntl.h>
#include <unistd.h>
#include "../lib/rp2350-sound.h"

globalsoundpos channelSoundPos[MIX_CHANNELS];

boolean AdLibPresent, SoundBlasterPresent, SBProPresent, SoundPositioned;
byte    SoundMode, DigiMode, MusicMode;
word    NumDigi;
digiinfo *DigiList;
int     DigiMap[LASTSOUND];
int     DigiChannel[STARTMUSIC - STARTDIGISOUNDS];

static int      snd_fd = -1;
static int      next_left, next_right;
static byte     digi_loaded[RP_SND_MAX_SAMPLES];
static int      chan_last_l[MIX_CHANNELS];
static int      chan_last_r[MIX_CHANNELS];
static int      round_robin_ch = 2;

static int      cur_sfx_sound = -1;
static word     cur_sfx_priority;
static int      cur_digi_sound = -1;
static int      cur_digi_ch = -1;
static int      cur_music_chunk = -1;
static int      cur_music_off;

static uint16_t read_u16_le(const byte *p)
{
    return (uint16_t)p[0] | ((uint16_t)p[1] << 8);
}

static uint32_t read_u32_le(const byte *p)
{
    return (uint32_t)p[0]
         | ((uint32_t)p[1] << 8)
         | ((uint32_t)p[2] << 16)
         | ((uint32_t)p[3] << 24);
}

/*
 * Map Wolf3D attenuation (0 = adjacent/loudest, 8 = far, >=15 = silent)
 * to /dev/sound 0..255 volume.
 */
static uint8_t pos_to_vol(int pos)
{
    static const uint8_t table[16] = {
        255, 224, 192, 160, 128, 96, 64, 40,
         24,  18,  14,  10,   7,  4,  2,  0
    };
    if (pos <= 0)
        return 255;
    if (pos >= 15)
        return 0;
    return table[pos];
}

static int get_info(struct rp_snd_info *info)
{
    if (snd_fd < 0)
        return -1;
    return ioctl(snd_fd, RP_SND_INFO, info);
}

void Delay (int32_t wolfticks)
{
    if (wolfticks > 0)
        SDL_Delay ((wolfticks * 100) / 7);
}

static void setup_digi_list(void)
{
    uint32_t page_size;
    byte *info_page;
    word count, i;

    if (ChunksInFile == 0 || PMSoundStart >= ChunksInFile)
        return;

    page_size = PM_GetPageSize(ChunksInFile - 1);
    count = (word)(page_size / 4);
    if (count == 0)
        return;

    info_page = PM_GetPage(ChunksInFile - 1);
    DigiList = (digiinfo *)SafeMalloc(count * sizeof(digiinfo));
    NumDigi = 0;

    for (i = 0; i < count; i++)
    {
        uint32_t sp = read_u16_le(info_page + i * 4);
        uint32_t len = read_u16_le(info_page + i * 4 + 2);
        if (sp >= (uint32_t)(ChunksInFile - 1 - PMSoundStart))
            break;
        DigiList[i].startpage = sp;
        DigiList[i].length = len;
        NumDigi = i + 1;
    }
}

void SD_Startup (void)
{
    int i;

    for (i = 0; i < LASTSOUND; i++)
        DigiMap[i] = -1;
    for (i = 0; i < STARTMUSIC - STARTDIGISOUNDS; i++)
        DigiChannel[i] = -1;
    for (i = 0; i < MIX_CHANNELS; i++)
    {
        channelSoundPos[i].valid = 0;
        chan_last_l[i] = -1;
        chan_last_r[i] = -1;
    }
    memset(digi_loaded, 0, sizeof(digi_loaded));

    SoundMode = sdm_Off;
    MusicMode = smm_Off;
    DigiMode = sds_Off;
    AdLibPresent = false;
    SoundBlasterPresent = false;
    SBProPresent = false;
    SoundPositioned = false;
    cur_sfx_sound = -1;
    cur_sfx_priority = 0;
    cur_digi_sound = -1;
    cur_digi_ch = -1;
    cur_music_chunk = -1;
    cur_music_off = 0;

    snd_fd = open("/dev/sound", O_RDWR);
    if (snd_fd < 0)
        return;

    ioctl(snd_fd, RP_SND_RESET);
    AdLibPresent = true;
    SoundBlasterPresent = true;
    SBProPresent = true;

    setup_digi_list();
}

void SD_Shutdown (void)
{
    if (snd_fd >= 0)
    {
        SD_MusicOff();
        SD_StopSound();
        SD_StopDigitized();
        close(snd_fd);
        snd_fd = -1;
    }
    free(DigiList);
    DigiList = NULL;
    NumDigi = 0;
}

void SD_PrepareSound (int which)
{
    uint32_t len, copied, page, max_page;
    byte *buf;
    struct rp_snd_sample_load req;

    if (snd_fd < 0 || !DigiList)
        return;
    if (which < 0 || which >= (int)NumDigi || which >= RP_SND_MAX_SAMPLES)
        return;
    if (digi_loaded[which])
        return;

    len = DigiList[which].length;
    if (len == 0 || len > 65536)
        return;

    buf = (byte *)malloc(len);
    if (!buf)
        return;

    copied = 0;
    page = PMSoundStart + DigiList[which].startpage;
    max_page = (ChunksInFile > 0) ? (uint32_t)(ChunksInFile - 1) : 0;

    while (copied < len && page < max_page)
    {
        uint32_t psz = PM_GetPageSize((int)page);
        byte *src = PM_GetPage((int)page);
        uint32_t take = len - copied;
        if (take > psz)
            take = psz;
        if (take == 0)
            break;
        memcpy(buf + copied, src, take);
        copied += take;
        page++;
    }

    if (copied > 0)
    {
        memset(&req, 0, sizeof(req));
        req.id = (uint32_t)which;
        req.data_ptr = (uint32_t)(uintptr_t)buf;
        req.len = copied;
        req.rate_hz = 7000;
        req.fmt = RP_SND_FMT_U8_MONO;
        if (ioctl(snd_fd, RP_SND_SAMPLE_LOAD, &req) == 0)
            digi_loaded[which] = 1;
    }
    free(buf);
}

int SD_GetChannelForDigi (int which)
{
    struct rp_snd_info info;
    int ch, i;

    if (which >= 0 && which < STARTMUSIC - STARTDIGISOUNDS)
    {
        ch = DigiChannel[which];
        if (ch >= 0 && ch < MIX_CHANNELS)
            return ch;
    }

    if (get_info(&info) == 0)
    {
        for (i = 2; i < MIX_CHANNELS; i++)
        {
            if ((info.active & (1u << i)) == 0)
                return i;
        }
    }

    ch = round_robin_ch;
    round_robin_ch++;
    if (round_robin_ch >= MIX_CHANNELS)
        round_robin_ch = 2;
    return ch;
}

void SD_PositionSound (int leftvol, int rightvol)
{
    next_left = leftvol;
    next_right = rightvol;
    SoundPositioned = true;
}

void SD_SetPosition (int channel, int leftvol, int rightvol)
{
    struct rp_snd_info info;
    struct rp_snd_pcm_ctl ctl;
    uint8_t vl, vr;

    if (snd_fd < 0 || channel < 0 || channel >= MIX_CHANNELS)
        return;

    if (get_info(&info) == 0 && (info.active & (1u << channel)) == 0)
    {
        channelSoundPos[channel].valid = 0;
        chan_last_l[channel] = -1;
        chan_last_r[channel] = -1;
        return;
    }

    vl = pos_to_vol(leftvol);
    vr = pos_to_vol(rightvol);
    if (chan_last_l[channel] == (int)vl && chan_last_r[channel] == (int)vr)
        return;

    ctl.ch = (uint8_t)channel;
    ctl.op = RP_SND_PCM_VOL;
    ctl.vol_l = vl;
    ctl.vol_r = vr;
    if (ioctl(snd_fd, RP_SND_PCM_CTL, &ctl) == 0)
    {
        chan_last_l[channel] = (int)vl;
        chan_last_r[channel] = (int)vr;
    }
}

int SD_PlayDigitized (word which, int leftpos, int rightpos)
{
    struct rp_snd_pcm_play play;
    int ch;

    if (snd_fd < 0 || DigiMode != sds_SoundBlaster)
        return 0;
    if (which >= RP_SND_MAX_SAMPLES)
        return 0;
    if (!digi_loaded[which])
        SD_PrepareSound((int)which);
    if (!digi_loaded[which])
        return 0;

    ch = SD_GetChannelForDigi((int)which);
    play.ch = (uint8_t)ch;
    play.vol_l = pos_to_vol(leftpos);
    play.vol_r = pos_to_vol(rightpos);
    play.flags = 0;
    play.id = (uint32_t)which;
    if (ioctl(snd_fd, RP_SND_PCM_PLAY, &play) != 0)
        return 0;

    channelSoundPos[ch].valid = 0;
    chan_last_l[ch] = (int)play.vol_l;
    chan_last_r[ch] = (int)play.vol_r;
    return ch + 1;
}

void SD_StopDigitized (void)
{
    struct rp_snd_pcm_ctl ctl;
    int i;

    for (i = 0; i < MIX_CHANNELS; i++)
    {
        channelSoundPos[i].valid = 0;
        chan_last_l[i] = -1;
        chan_last_r[i] = -1;
    }
    cur_digi_ch = -1;
    cur_digi_sound = -1;
    if (snd_fd < 0)
        return;

    ctl.ch = RP_SND_CH_AUTO;
    ctl.op = RP_SND_PCM_STOP;
    ctl.vol_l = 0;
    ctl.vol_r = 0;
    ioctl(snd_fd, RP_SND_PCM_CTL, &ctl);
}

static boolean sfx_is_playing(const struct rp_snd_info *info)
{
    if (cur_sfx_sound < 0)
        return false;
    if (SoundMode == sdm_AdLib && (info->active & RP_SND_ACT_OPL_SFX))
        return true;
    if (SoundMode == sdm_PC && (info->active & RP_SND_ACT_PCSPK))
        return true;
    cur_sfx_sound = -1;
    cur_sfx_priority = 0;
    return false;
}

word SD_SoundPlaying (void)
{
    struct rp_snd_info info;

    if (snd_fd < 0 || (cur_sfx_sound < 0 && cur_digi_ch < 0))
        return 0;
    if (get_info(&info) != 0)
        return 0;

    if (sfx_is_playing(&info))
        return (word)cur_sfx_sound;

    if (cur_digi_ch >= 0)
    {
        if (info.active & (1u << cur_digi_ch))
            return (cur_digi_sound >= 0) ? (word)cur_digi_sound : 0;
        cur_digi_ch = -1;
        cur_digi_sound = -1;
    }

    return 0;
}

boolean SD_PlaySound (int sound)
{
    int lp = 0, rp = 0;
    boolean positioned = SoundPositioned;

    SoundPositioned = false;
    if (positioned)
    {
        lp = next_left;
        rp = next_right;
    }

    if (snd_fd < 0 || sound < 0 || sound >= LASTSOUND)
        return false;

    if (DigiMode == sds_SoundBlaster && DigiMap[sound] != -1)
    {
        int ch = SD_PlayDigitized((word)DigiMap[sound], lp, rp);
        if (ch > 0)
        {
            cur_digi_sound = sound;
            cur_digi_ch = ch - 1;
            return (boolean)ch;
        }
    }

    if (SoundMode == sdm_Off)
        return false;

    if (SoundMode == sdm_AdLib)
    {
        AdLibSound *as = (AdLibSound *)audiosegs[STARTADLIBSOUNDS + sound];
        struct rp_snd_info info;
        struct rp_snd_opl_sfx req;

        if (!as || as->common.length == 0)
            return false;
        if (cur_sfx_sound >= 0 && get_info(&info) == 0 && sfx_is_playing(&info) &&
            as->common.priority < cur_sfx_priority)
            return false;

        memset(&req, 0, sizeof(req));
        req.inst[0]  = as->inst.mChar;
        req.inst[1]  = as->inst.cChar;
        req.inst[2]  = as->inst.mScale;
        req.inst[3]  = as->inst.cScale;
        req.inst[4]  = as->inst.mAttack;
        req.inst[5]  = as->inst.cAttack;
        req.inst[6]  = as->inst.mSus;
        req.inst[7]  = as->inst.cSus;
        req.inst[8]  = as->inst.mWave;
        req.inst[9]  = as->inst.cWave;
        req.inst[10] = as->inst.nConn;
        req.block    = as->block;
        req.vol_l    = pos_to_vol(lp);
        req.vol_r    = pos_to_vol(rp);
        req.data_ptr = (uint32_t)(uintptr_t)as->data;
        req.len      = as->common.length;

        if (ioctl(snd_fd, RP_SND_OPL_SFX_PLAY, &req) == 0)
        {
            cur_sfx_sound = sound;
            cur_sfx_priority = as->common.priority;
        }
        return false;
    }

    if (SoundMode == sdm_PC)
    {
        byte *raw = audiosegs[STARTPCSOUNDS + sound];
        uint32_t len;
        uint16_t prio;
        uint8_t vl, vr;
        struct rp_snd_info info;
        struct rp_snd_pcspk req;

        if (!raw)
            return false;
        len = read_u32_le(raw);
        prio = read_u16_le(raw + 4);
        if (len == 0)
            return false;
        if (cur_sfx_sound >= 0 && get_info(&info) == 0 && sfx_is_playing(&info) &&
            prio < cur_sfx_priority)
            return false;

        vl = pos_to_vol(lp);
        vr = pos_to_vol(rp);
        req.data_ptr = (uint32_t)(uintptr_t)(raw + ORIG_SOUNDCOMMON_SIZE);
        req.len = len;
        req.vol = (vl > vr) ? vl : vr;

        if (ioctl(snd_fd, RP_SND_PCSPK_PLAY, &req) == 0)
        {
            cur_sfx_sound = sound;
            cur_sfx_priority = prio;
        }
        return false;
    }

    return false;
}

void SD_StopSound (void)
{
    cur_sfx_sound = -1;
    cur_sfx_priority = 0;
    if (snd_fd < 0)
        return;

    ioctl(snd_fd, RP_SND_OPL_SFX_STOP);
    ioctl(snd_fd, RP_SND_PCSPK_STOP);
}

void SD_WaitSoundDone (void)
{
    while (SD_SoundPlaying())
        SDL_Delay(5);
}

void SD_ContinueMusic (int chunk, int startoffs)
{
    int32_t chunk_size;
    byte *seg;
    uint16_t imf_len;
    byte *imf_data;
    uint32_t data_len;
    struct rp_snd_music req;

    cur_music_chunk = chunk;
    cur_music_off = startoffs;

    if (snd_fd < 0 || MusicMode != smm_AdLib)
        return;

    chunk_size = CA_CacheAudioChunk(chunk);
    seg = audiosegs[chunk];
    if (!seg || chunk_size < 4)
        return;

    imf_len = read_u16_le(seg);
    if (imf_len == 0)
    {
        imf_data = seg;
        data_len = (uint32_t)chunk_size;
    }
    else
    {
        imf_data = seg + 2;
        data_len = imf_len;
        if (data_len > (uint32_t)(chunk_size - 2))
            data_len = (uint32_t)(chunk_size - 2);
    }

    if (data_len < 4)
        return;
    if (startoffs < 0 || (uint32_t)startoffs >= data_len)
        startoffs = 0;

    req.data_ptr = (uint32_t)(uintptr_t)imf_data;
    req.len = data_len;
    req.start_off = (uint16_t)(startoffs & ~3);
    req.rate_hz = 700;
    ioctl(snd_fd, RP_SND_OPL_MUSIC_PLAY, &req);
}

void SD_StartMusic (int chunk)
{
    SD_ContinueMusic(chunk, 0);
}

void SD_MusicOn (void)
{
    if (snd_fd < 0 || MusicMode != smm_AdLib)
        return;
    if (cur_music_chunk >= STARTMUSIC)
        SD_ContinueMusic(cur_music_chunk, cur_music_off);
}

void SD_FadeOutMusic (void)
{
    struct rp_snd_music_ctl ctl;

    if (snd_fd < 0 || MusicMode != smm_AdLib)
        return;
    ctl.op = RP_SND_MUSIC_FADE;
    ctl.arg = 1500;
    ioctl(snd_fd, RP_SND_OPL_MUSIC_CTL, &ctl);
}

int SD_MusicOff (void)
{
    struct rp_snd_info info;
    struct rp_snd_music_ctl ctl;
    int pos = cur_music_off;

    if (snd_fd < 0)
        return 0;
    if (get_info(&info) == 0 && (info.active & RP_SND_ACT_MUSIC))
    {
        pos = (int)info.music_pos;
        cur_music_off = pos;
    }

    ctl.op = RP_SND_MUSIC_STOP;
    ctl.arg = 0;
    ioctl(snd_fd, RP_SND_OPL_MUSIC_CTL, &ctl);
    return pos;
}

boolean SD_MusicPlaying (void)
{
    struct rp_snd_info info;

    if (snd_fd < 0 || MusicMode != smm_AdLib)
        return false;
    if (get_info(&info) != 0)
        return false;
    return (info.active & RP_SND_ACT_MUSIC) != 0;
}

boolean SD_SetSoundMode (byte mode)
{
    SD_StopSound();
    if (snd_fd < 0)
    {
        SoundMode = sdm_Off;
        return mode == sdm_Off;
    }
    switch (mode)
    {
        case sdm_Off:
        case sdm_PC:
        case sdm_AdLib:
            SoundMode = mode;
            return true;
        default:
            SoundMode = sdm_Off;
            return false;
    }
}

boolean SD_SetMusicMode (byte mode)
{
    SD_MusicOff();
    if (snd_fd < 0)
    {
        MusicMode = smm_Off;
        return mode == smm_Off;
    }
    switch (mode)
    {
        case smm_Off:
        case smm_AdLib:
            MusicMode = mode;
            return true;
        default:
            MusicMode = smm_Off;
            return false;
    }
}

void SD_SetDigiDevice (byte mode)
{
    SD_StopDigitized();
    if (snd_fd < 0)
    {
        DigiMode = sds_Off;
        return;
    }
    if (mode == sds_SoundBlaster)
        DigiMode = sds_SoundBlaster;
    else
        DigiMode = sds_Off;
}
