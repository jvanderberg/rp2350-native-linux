/* SPDX-License-Identifier: GPL-2.0-only */
/* A Linux frontend for Matt Evans' umac, using the Glass console. */
#include <linux/input-event-codes.h>
#include <sys/stat.h>
#include <limits.h>
#include "../lib/glass.h"
#include "../lib/rp2350-sound.h"
#include "umac.h"
#include "m68k.h"
#include "keymap.h"
#ifdef MAC_SAMPLE
#include "sampler.h"
#endif

_Static_assert(DISP_WIDTH == 640 && DISP_HEIGHT == 480, "Mac bitmap must fill Glass");
static struct glass screen;
static _Alignas(4) uint8_t ram[RAM_SIZE], rom[ROM_SIZE];
static disc_descr_t drives[DISC_NUM_DRIVES];
static int disk = -1;
static volatile sig_atomic_t quit;

static void stop(int sig)
{
    (void)sig;
    quit = 1;
}

/* Use the block callbacks so even a large image costs no guest RAM. */
static int transfer(int fd, uint8_t *data, unsigned off, unsigned len, int writing)
{
    while (len) {
        ssize_t n = writing ? pwrite(fd, data, len, off) : pread(fd, data, len, off);
        if (n < 0 && errno == EINTR)
            continue;
        if (n <= 0) {
            if (!n) errno = EIO;
            perror(writing ? "mac: write" : "mac: read");
            return -1;
        }
        data += n;
        off += n;
        len -= n;
    }
    return 0;
}

static int read_disk(void *ctx, uint8_t *data, unsigned off, unsigned len)
{
    return transfer(*(int *)ctx, data, off, len, 0);
}

static int write_disk(void *ctx, uint8_t *data, unsigned off, unsigned len)
{
    return transfer(*(int *)ctx, data, off, len, 1);
}

int mac_plus_dispatch, mac_plus_ramtest, mac_plus_resources;

static unsigned rom_span(unsigned start, unsigned end)
{
    unsigned code = 0;
    for (unsigned i = start; i < end; ++i)
        code = code * 31 + rom[i];
    return code;
}

static int load_rom(const char *path)
{
    struct stat st;
    int fd = open(path, O_RDONLY);
    if (fd < 0 || fstat(fd, &st) < 0) {
        perror(path);
        if (fd >= 0) close(fd);
        return -1;
    }
    int ok = st.st_size == ROM_SIZE && !transfer(fd, rom, 0, ROM_SIZE, 0);
    close(fd);
    uint32_t sum = 0;
    for (int i = 4; ok && i < ROM_SIZE; i += 2)
        sum += READ_WORD(rom, i);
    if (!ok || sum != 0x4d1f8172 || rom_patch(rom)) {
        fprintf(stderr, "mac: expected a 128 KiB Mac Plus v3 ROM (4d1f8172)\n");
        return -1;
    }
    /* Enable translated spans only for the profiled Plus v3 code.
     * Fingerprint the in-memory image after installing the driver. */
    mac_plus_dispatch = rom_span(0x1f52, 0x1fba) == 0xd568d88d;
    mac_plus_ramtest = rom_span(0xe82, 0xeaa) == 0x9e60c3c8;
    mac_plus_resources = rom_span(0x13f10, 0x13f30) == 0x31d0483f;
    return 0;
}

static int open_disk(const char *path, int writable)
{
    struct stat st;
    uint8_t sig[2];
    disk = open(path, writable ? O_RDWR : O_RDONLY);
    if (disk < 0 || fstat(disk, &st) < 0) {
        perror(path);
        if (disk >= 0) close(disk);
        return -1;
    }
    if (!S_ISREG(st.st_mode) || st.st_size < 1024 || st.st_size > UINT_MAX ||
        st.st_size % 512 || read_disk(&disk, sig, 0, 2) || memcmp(sig, "LK", 2)) {
        fprintf(stderr, "mac: expected a raw boot disk with LK boot blocks and 512-byte sectors\n");
        close(disk);
        return -1;
    }
    drives[0] = (disc_descr_t){
        .size = st.st_size, .read_only = !writable, .op_ctx = &disk,
        .op_read = read_disk, .op_write = writable ? write_disk : NULL
    };
    return 0;
}

/* An original 68000 reset program for checking the whole video path
 * without a Mac ROM. Draw diagonal stripes in the high RAM alias. */
static void pattern_rom(void)
{
    static const uint8_t code[] = {
        0x20,0x7c, 0,0,0,0,              /* movea.l #screen,a0 */
        0x30,0x3c, (DISP_HEIGHT - 1) >> 8, (DISP_HEIGHT - 1) & 255, /* rows - 1 */
        0x22,0x3c, 0xff,0,0xff,0,        /* move.l #$ff00ff00,d1 */
        0x74,DISP_WIDTH / 32 - 1,        /* row: moveq #longs_per_row-1,d2 */
        0x20,0xc1,                       /* word: move.l d1,(a0)+ */
        0x51,0xca, 0xff,0xfc,            /* dbra d2,word */
        0xe2,0x99,                       /* ror.l #1,d1 */
        0x51,0xc8, 0xff,0xf4,            /* dbra d0,row */
        0x60,0xfe                        /* bra.s . */
    };
    WRITE_LONG(rom, 0, RAM_HIGH_ADDR + RAM_SIZE);
    WRITE_LONG(rom, 4, ROM_ADDR + 8);
    memcpy(rom + 8, code, sizeof code);
    WRITE_LONG(rom, 10, RAM_HIGH_ADDR + umac_get_fb_offset());
}

static uint16_t expanded[256];

/* The other page needs the changes from the previous flip too. */
static uint32_t previous_bands;

static void init_video(struct glass *g)
{
    umac_dirty = FB_ALL;
    previous_bands = 0;
    /* Zero is white. Duplicate each Mac bit for older two-bit displays. */
    static const uint8_t palette[4 * 3] = {255, 255, 255};
    if (g->format == GLASS_640x480x2) {
        for (unsigned b = 0; b < 256; ++b) {
            uint8_t *pair = (uint8_t *)&expanded[b];
            pair[0] = pair[1] = 0;
            for (int i = 0; i < 8; ++i)
                if (b & (0x80 >> i))
                    pair[i / 4] |= 0xc0 >> (2 * (i % 4));
        }
    }
    glass_palette(g, palette);
    memset(g->away, 0xff, g->bytes);
    if (g->active)
        glass_take_(g);
}

static int update_page(uint8_t *dst, int mono)
{
    uint32_t changed = umac_dirty & FB_ALL;
    uint32_t bands = changed | previous_bands;
    if (!bands)
        return 0;
    previous_bands = changed;
    umac_dirty = 0;
    const uint8_t *src = ram + umac_get_fb_offset();
    while (bands) {
        /* Combine adjacent bands into a single copy. */
        unsigned first = __builtin_ctz(bands);
        unsigned count = __builtin_ctz(~(bands >> first));
        unsigned start = (first - 1) * FB_BAND;
        unsigned end = start + count * FB_BAND;
        if (mono) {
            memcpy(dst + start, src + start, end - start);
        } else {
            uint16_t *pairs = (uint16_t *)dst;
            for (unsigned i = start; i < end; ++i)
                pairs[i] = expanded[src[i]];
        }
        bands &= ~((1u << (first + count)) - 1);
    }
    glass_barrier_();
    return 1;
}

/* Leave pending updates queued until the previous flip has finished. */
static void present(struct glass *g)
{
    if (!g->active || glass_rd_(g, GLASS_SHOWN_AT_OFF_) != glass_rd_(g, GLASS_SHOW_AT_OFF_))
        return;
    if (!update_page(glass_canvas(g), g->format == GLASS_640x480x1))
        return;
    glass_wr_(g, GLASS_SHOW_AT_OFF_, g->back * g->bytes);
    g->back ^= 1;
}

/* A Plus scans 370 sound words between vertical blanks, even with the
 * desktop resized. The low bytes control the floppy motor. */
enum { SOUND_FRAMES = 370, SOUND_HZ = 22255, TICK_US = 16626 };
static int sound = -1, sound_failed, sound_tail;

/* Risk normally disposes each channel before playing its next effect.
 * Its Quit dialog leaves the last one open. On a Plus, System 6 then
 * refuses to allocate the sampled synthesizer for Finder (-201).
 * Only clean up a channel we saw Risk create, play and leave in its
 * globals. Let the guest free it while the application heap still exists. */
unsigned mac_sound_trap(unsigned op, unsigned sp)
{
    static unsigned slot, channel;
    enum { Dispose = 0xa801, Play = 0xa805, New = 0xa807, Exit = 0xa9f4 };
    sp = ADR24(sp);
    if (op == Dispose || op == Exit) {
        unsigned old = channel, addr = slot;
        slot = channel = 0;
        if (op == Exit && old && sp >= 8 && addr > sp && READ_LONG(ram, addr) == old &&
            ram[0x15a] == 6 && ram[0x27e] == 5 && !memcmp(ram + 0x910, "\004risk", 5))
            return old;
        return 0;
    }
    if (sp > RAM_SIZE - 14 || ram[0x15a] != 6 ||
        memcmp(ram + 0x910, "\004risk", 5))
        return 0;
    if (op == New) {
        unsigned addr = ADR24(READ_LONG(ram, sp + 10));
        slot = addr > sp && addr <= RAM_SIZE - 4 && !READ_LONG(ram, addr) ? addr : 0;
        channel = 0;
    } else if (op == Play && slot) {
        unsigned ptr = READ_LONG(ram, sp + 6);
        channel = ptr && ptr < RAM_SIZE && READ_LONG(ram, slot) == ptr ? ptr : 0;
    }
    return 0;
}

/* System 6 can fill and erase a short effect between two vertical blanks.
 * During silence keep the non-silent samples from each CPU slice. Use
 * them only if the normal end-of-frame scan missed the entire sound. */
static uint8_t brief[SOUND_FRAMES];
static int brief_volume, last_audio;

static void capture_brief_sound(void)
{
    if (last_audio || sound_failed || (via_read(11 << 9) & 0x80) ||
        !(via_read(2 << 9) & 0x80) || (via_read(0) & 0x80))
        return;
    int a = via_read(1 << 9);
    if (!(a & 7))
        return;
    const uint8_t *page = ram + RAM_SIZE - ((a & 8) ? 0x300 : 0x5f00);
    for (int i = 0; i < SOUND_FRAMES; ++i) {
        if (page[2 * i] != 128) {
            brief[i] = page[2 * i] ^ 128;
            brief_volume = a & 7;
        }
    }
}

static int render_sound(int16_t *pcm)
{
    static int until_toggle, high;
    int a = via_read(1 << 9), volume = a & 7;
    const uint8_t *page = ram + RAM_SIZE - ((a & 8) ? 0x300 : 0x5f00);
    int acr = via_read(11 << 9);
    int timer = acr & 0x80;
    int load = via_take_t1_load();

    /* VIA Timer 1 can drive PB7 instead of the output register. Work in
     * fifths of a VIA tick (35.2 ticks per sample), carrying phase between
     * buffers. A latch-only write changes the next half-period. */
    if (load >= 0) {
        until_toggle = (load + 2) * 5;
        high = 0;
    }
    if (!(via_read(2 << 9) & 0x80) || (!timer && (via_read(0) & 0x80)))
        volume = 0;
    if (!timer && !volume) {
        memset(pcm, 0, SOUND_FRAMES * 2 * sizeof(*pcm));
        return 0;
    }
    int gain = (volume * 128 + 3) / 7;
    int period = timer ? ((via_read(6 << 9) | (via_read(7 << 9) << 8)) + 2) * 5 : 0;
    int audible = 0;
    for (int i = 0; i < SOUND_FRAMES; ++i) {
        int sample = page[2 * i];
        if (timer) {
            /* PB7 gates the unsigned amplitude on and off. Center it
             * around zero so a constant amplitude produces a square wave. */
            sample = !until_toggle ? 0 : high ? -sample : sample;
            if (until_toggle) {
                until_toggle -= 176;
                while (until_toggle <= 0) {
                    if (!(acr & 0x40)) {
                        until_toggle = 0;
                        break;
                    }
                    high ^= 1;
                    until_toggle += period;
                }
            }
        } else {
            sample = (sample - 128) * 2;
        }
        pcm[2 * i] = pcm[2 * i + 1] = sample * gain;
        audible |= sample * gain;
    }
    return audible != 0;
}

static void close_sound(void)
{
    if (sound >= 0)
        close(sound);
    sound = -1;
    sound_failed = 0;
    sound_tail = 0;
    last_audio = brief_volume = 0;
    memset(brief, 0, sizeof brief);
}

static int finish_sound(int16_t *pcm)
{
    last_audio = render_sound(pcm);
    if (brief_volume) {
        if (!last_audio) {
            int gain = ((brief_volume * 128 + 3) / 7) * 2;
            for (int i = 0; i < SOUND_FRAMES; ++i)
                pcm[2 * i] = pcm[2 * i + 1] = (int8_t)brief[i] * gain;
            last_audio = 1;
        }
        memset(brief, 0, sizeof brief);
        brief_volume = 0;
    }
    return last_audio;
}

static void play_sound(void)
{
    /* Prime the DMA halves with one block of silence. Preserve short
     * rests, then let the amplifier go into standby during long pauses. */
    static int16_t blocks[2][SOUND_FRAMES * 2];
    if (sound_failed)
        return;
    int prime = !sound_tail;
    if (finish_sound(blocks[1]))
        sound_tail = 3;
    else if (sound_tail)
        --sound_tail;
    else
        return;
    if (sound < 0) {
        struct rp_snd_stream_start start = { SOUND_HZ, 192, 192, 2048 };
        sound = open("/dev/sound", O_RDWR | O_CLOEXEC);
        if (sound < 0 || ioctl(sound, RP_SND_STREAM_START, &start) < 0)
            goto failed;
    }
    /* The stream write reports the accepted prefix. Drop any overflow
     * instead of blocking the emulator when the mixer falls behind. */
    struct rp_snd_stream_write w = {
        .data_ptr = (uint32_t)(uintptr_t)blocks[!prime], .frames = prime ? 2 * SOUND_FRAMES : SOUND_FRAMES
    };
    if (ioctl(sound, RP_SND_STREAM_WRITE, &w) < 0 && errno != EINTR)
        goto failed;
    return;
failed:
    perror("mac: continuing silently, /dev/sound");
    close_sound();
    sound_failed = 1;
}

/* The original keyboard's one-byte codes. Bit 7 is reserved for key-up. */
#define KEYCODE(k, m) [KEY_##k] = (MKC_##m << 1) | 1
#define SAME(k) KEYCODE(k, k)
static const uint8_t keys[] = {
    SAME(A), SAME(B), SAME(C), SAME(D), SAME(E), SAME(F), SAME(G), SAME(H),
    SAME(I), SAME(J), SAME(K), SAME(L), SAME(M), SAME(N), SAME(O), SAME(P),
    SAME(Q), SAME(R), SAME(S), SAME(T), SAME(U), SAME(V), SAME(W), SAME(X),
    SAME(Y), SAME(Z), SAME(0), SAME(1), SAME(2), SAME(3), SAME(4), SAME(5),
    SAME(6), SAME(7), SAME(8), SAME(9),
    KEYCODE(LEFTMETA, Command), KEYCODE(RIGHTMETA, Command),
    KEYCODE(LEFTCTRL, Command), KEYCODE(RIGHTCTRL, Command),
    KEYCODE(LEFTALT, Option), KEYCODE(RIGHTALT, Option),
    KEYCODE(LEFTSHIFT, Shift), KEYCODE(RIGHTSHIFT, Shift),
    KEYCODE(CAPSLOCK, CapsLock), KEYCODE(TAB, Tab), KEYCODE(ENTER, Return),
    KEYCODE(SPACE, Space), KEYCODE(BACKSPACE, BackSpace), KEYCODE(ESC, Escape),
    KEYCODE(MINUS, Minus), KEYCODE(EQUAL, Equal), KEYCODE(BACKSLASH, BackSlash),
    KEYCODE(COMMA, Comma), KEYCODE(DOT, Period), KEYCODE(SLASH, Slash),
    KEYCODE(SEMICOLON, SemiColon), KEYCODE(APOSTROPHE, SingleQuote),
    KEYCODE(LEFTBRACE, LeftBracket), KEYCODE(RIGHTBRACE, RightBracket),
    KEYCODE(GRAVE, Grave)
};

static uint8_t held[sizeof keys];
static int button;

/* Two one-bit pages leave 75 KiB before the pointer. Keep the cache
 * below the palette and discard it before another VT can use Glass. */
enum { PAGE_BYTES = DISP_WIDTH * DISP_HEIGHT / 8,
       CACHE_OFFSET = GLASS_PALETTE8_ - ROM_CACHE_BYTES };
_Static_assert(GLASS_FB_ + 2 * PAGE_BYTES <= CACHE_OFFSET, "one-bit pages overlap cache");

static void screen_cache(int enable)
{
    if (!screen.active || screen.format != GLASS_640x480x1)
        return;
    uint8_t *cache = (uint8_t *)screen.area + CACHE_OFFSET;
    umac_cache_code(enable ? cache : NULL);
    if (!enable)
        memset(cache, 0, ROM_CACHE_BYTES);
}

static void key(unsigned code, int down)
{
    if (code >= sizeof keys || !keys[code] || held[code] == down)
        return;
    held[code] = down;
    for (unsigned i = 0; i < sizeof keys; i++)
        if (i != code && held[i] && keys[i] == keys[code])
            return;
    umac_kbd_event(keys[code], down);
}

static void on_switch(int active)
{
    umac_dirty = FB_ALL;
    if (!active) {
        close_sound();
        for (unsigned i = 0; i < sizeof keys; i++)
            key(i, 0);
        button = 0;
        umac_mouse(0, 0, 0);
    }
}

static void input(void)
{
    int active = screen.active;
    /* A release arriving after this check must wait for the next poll,
     * so Glass never hands off the console before we drop the ROM copy. */
    if (glass_acquire_ || glass_release_ || !screen.active) {
        screen_cache(0);
        glass_switches_(&screen);
        screen_cache(1);
    }
    if (!active || !screen.active)
        umac_dirty = FB_ALL;
    if (active && !screen.active) {
        close_sound();
        for (unsigned i = 0; i < sizeof keys; i++)
            key(i, 0);
        button = 0;
        umac_mouse(0, 0, 0);
    }
    struct glass_event e;
    while (glass_event(&screen, &e)) {
        if (e.type == EV_REL && e.code == REL_X)
            umac_mouse(e.value, 0, button);
        if (e.type == EV_REL && e.code == REL_Y)
            umac_mouse(0, -e.value, button);
        if (e.type != EV_KEY || e.value == 2)
            continue;
        if (e.code == KEY_F12 && e.value)
            quit = 1;
        else if (e.code == BTN_LEFT) {
            button = e.value;
            umac_mouse(0, 0, button);
        } else
            key(e.code, e.value);
    }
}

static uint64_t now_us(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000000 + t.tv_nsec / 1000;
}

static int run(void)
{
    if (umac_init(ram, rom, drives) ||
        glass_open_format(&screen, GLASS_640x480x1, GLASS_KEEP_SIGNALS | GLASS_ALLOW_DEPTH2))
        return 1;
    screen.on_switch = on_switch;
    screen.quit = &quit;
    init_video(&screen);
    screen_cache(1);
    uint64_t tick = now_us(), second = tick + 1000000;

    int done = 0;
    while (!quit && !done) {
        input();
        if (!screen.active) {
            glass_sleep_ms_(20);
            continue;
        }
        done = umac_loop();
        uint64_t now = now_us();
        if (now >= second) {
            umac_1hz_event();
            second = now + 1000000;
        }
        if (now >= tick) {
            tick += TICK_US;
            if (tick <= now) tick = now + TICK_US;
            play_sound();
            umac_vsync_event();
            present(&screen);
        } else {
            capture_brief_sound();
        }
    }
    close_sound();
    screen_cache(0);
    glass_close(&screen);
    return done < 0;
}

/* back is the next destination. The last completed page is the other
 * one, even if a frame with no dirty bands skipped the copy. */
static int replay_page_matches(const uint8_t *pages, unsigned back)
{
    return !memcmp(pages + (back ^ 1) * PAGE_BYTES, ram + umac_get_fb_offset(), PAGE_BYTES);
}

/* Replay a fixed System 6 Finder session. Drive guest clocks from the
 * 1 ms CPU quanta so different hosts run the same interrupt stream. */
static int benchmark(volatile uint32_t *area, uint8_t *pages)
{
    static const struct {
        int ms, x, y, down;
        const char *checkpoint;
    } steps[] = {
        {6000, -1, -1, 0, "reset"}, {9000, -1, -1, 0, "boot"},
        {2500, -1, -1, 0, "idle"},
        {500, 19, 9, 0, NULL}, {350, 19, 9, 1, NULL},
        {900, 70, 122, 1, NULL}, {2100, 70, 122, 0, "panel"},
        {1500, 240, 320, 0, NULL}, {100, 240, 320, 1, NULL}, {900, 240, 320, 0, NULL},
        {1500, 196, 299, 0, NULL}, {100, 196, 299, 1, NULL}, {900, 196, 299, 0, NULL},
        {1500, 334, 129, 0, NULL}, {100, 334, 129, 1, NULL}, {900, 334, 129, 0, "alert"}
    };
    if (umac_init(ram, rom, drives))
        return 1;
    if (pages)
        umac_cache_code((uint8_t *)area + CACHE_OFFSET);
    unsigned ms = 0, audio = 0, total = 0, back = 0, video = 0;
    umac_dirty = FB_ALL;
#ifdef MAC_SAMPLE
    if (start_sampling())
        return 1;
#endif
    uint64_t start = now_us();
    for (unsigned i = 0; i < sizeof steps / sizeof steps[0]; ++i) {
        for (int j = 0; j < steps[i].ms; ++j) {
            if (steps[i].x >= 0 && j % 6 == 0) {
                /* Low-memory Mouse point, in vertical/horizontal order. */
                int dx = steps[i].x - RAM_RD16(0x832);
                int dy = steps[i].y - RAM_RD16(0x830);
                umac_mouse((dx > 0) - (dx < 0), (dy < 0) - (dy > 0), steps[i].down);
            }
            if (quit || umac_loop())
                return 1;
            if (++ms % 1000 == 0)
                umac_1hz_event();
            if (ms * 60 % 1000 < 60) {
                int16_t pcm[2 * SOUND_FRAMES];
                finish_sound(pcm);
                for (int k = 0; k < 2 * SOUND_FRAMES; ++k)
                    audio = audio * 31 + (uint16_t)pcm[k];
                umac_vsync_event();
                if (pages) {
                    if (area[GLASS_OWNER_OFF_ / 4] != 1)
                        return 1;
                    uint64_t t = now_us();
                    if (update_page(pages + back * PAGE_BYTES, 1))
                        back ^= 1;
                    video += now_us() - t;
                }
            } else {
                capture_brief_sound();
            }
        }
        if (steps[i].checkpoint) {
#ifdef MAC_SAMPLE
            mark_samples(steps[i].checkpoint);
#endif
            unsigned elapsed = now_us() - start, image = 0;
            /* Each checkpoint falls on a vertical blank. Check the actual
             * output outside the timed interval, before hashing guest RAM. */
            if (pages && (area[GLASS_OWNER_OFF_ / 4] != 1 ||
                          !replay_page_matches(pages, back))) {
                fprintf(stderr, "mac: video verification failed at %s\n", steps[i].checkpoint);
                return 1;
            }
            const uint8_t *fb = ram + umac_get_fb_offset();
            for (int k = 0; k < DISP_WIDTH * DISP_HEIGHT / 8; ++k)
                image = image * 31 + fb[k];
            printf("%s %u us pc=%x screen=%08x audio=%08x\n", steps[i].checkpoint,
                   elapsed, m68k_get_reg(NULL, M68K_REG_PC), image, audio);
            fflush(stdout);
            total += elapsed;
            audio = 0;
            start = now_us();
        }
    }
    if (pages)
        printf("video %u us\n", video);
    printf("total %u us\n", total);
#ifdef MAC_SAMPLE
    print_samples();
#endif
    return 0;
}

/* In text mode the grid, font and palette end at 0x8500. Use two
 * offscreen pages above those, never changing owner, mode or SHOW_AT. */
static int benchmark_video(void)
{
    int fd = open("/dev/glass", O_RDWR | O_CLOEXEC);
    if (fd < 0)
        return 1;
    volatile uint32_t *area = mmap(NULL, GLASS_MAP_, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    close(fd);
    if (area == MAP_FAILED)
        return 1;
    int rc = 1;
    if (area[0] == GLASS_MAGIC_ && area[GLASS_VERSION_OFF_ / 4] == GLASS_VERSION_ &&
        area[GLASS_OWNER_OFF_ / 4] == 1) {
        enum { TEXT_END = 0x8500, SAVE_BYTES = GLASS_PALETTE8_ - TEXT_END };
        _Static_assert(TEXT_END + 2 * PAGE_BYTES <= CACHE_OFFSET, "offscreen page bounds");
        uint8_t *pages = (uint8_t *)area + TEXT_END;
        uint8_t *saved = malloc(SAVE_BYTES);
        if (saved) {
            memcpy(saved, pages, SAVE_BYTES);
            rc = benchmark(area, pages);
            umac_cache_code(NULL);
            if (area[GLASS_OWNER_OFF_ / 4] == 1)
                memcpy(pages, saved, SAVE_BYTES);
            free(saved);
        }
    } else {
        fprintf(stderr, "mac: video benchmark needs Glass in text mode\n");
    }
    munmap((void *)area, GLASS_MAP_);
    return rc;
}

int main(int argc, char **argv)
{
    int writable = argc == 4 && !strcmp(argv[1], "-w");
    int video = argc == 4 && !strcmp(argv[1], "--benchmark-video");
    int bench = video || (argc == 4 && !strcmp(argv[1], "--benchmark"));
    if (argc == 2 && !strcmp(argv[1], "--test-pattern")) {
        pattern_rom();
    } else if (argc == 3 + (writable || bench)) {
        if (load_rom(argv[argc - 2]) || open_disk(argv[argc - 1], writable))
            return 1;
    } else {
        fprintf(stderr, "usage: mac [-w|--benchmark|--benchmark-video] PLUS-V3.ROM BOOT.DSK | mac --test-pattern\n");
        return 2;
    }
    signal(SIGINT, stop);
    signal(SIGTERM, stop);
    signal(SIGHUP, stop);
    int rc = video ? benchmark_video() : bench ? benchmark(NULL, NULL) : run();
    if (disk >= 0) {
        if (writable && fsync(disk)) {
            perror("mac: sync disk");
            rc = 1;
        }
        close(disk);
    }
    return rc;
}
