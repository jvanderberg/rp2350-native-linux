// SPDX-License-Identifier: MIT
// Single-cartridge, statically linked libretro frontend for Glass.
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
#include <libretro.h>
#include "../lib/glass.h"
#include "../lib/pad.h"
#include "../lib/rp2350-sound.h"

#define WIDTH 320
#define HEIGHT 240
#define SCRATCH_SIZE (GLASS_PALETTE8_ - GLASS_FB_ - WIDTH*HEIGHT)
#define BUTTON(id) (1u << RETRO_DEVICE_ID_JOYPAD_##id)

static struct glass screen;
static struct pad pad;
static volatile sig_atomic_t quit;
static bool headless, paused, fast_forward, render = true;
static unsigned keys, buttons;
static int sound = -1;
static unsigned samples, audible, pictures, frames;
static uint32_t checksum;
static uint8_t *pixels;
static uint8_t palette[768];

static void stop(int sig)
{
    (void)sig;
    quit = 1;
}

static int64_t now_us(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (int64_t)t.tv_sec * 1000000 + t.tv_nsec / 1000;
}

static void log_message(enum retro_log_level level, const char *format, ...)
{
    if (level < RETRO_LOG_WARN)
        return;
    va_list ap;
    va_start(ap, format);
    vfprintf(stderr, format, ap);
    va_end(ap);
}

static bool environment(unsigned cmd, void *data)
{
    switch (cmd) {
    case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
        return *(enum retro_pixel_format *)data == RETRO_PIXEL_FORMAT_RGB565;
    case RETRO_ENVIRONMENT_GET_LOG_INTERFACE:
        ((struct retro_log_callback *)data)->log = log_message;
        return true;
    case RETRO_ENVIRONMENT_GET_INPUT_BITMASKS:
        return true;
    case RETRO_ENVIRONMENT_GET_AUDIO_VIDEO_ENABLE:
        *(int *)data = 2 | render;
        return true;
    case RETRO_ENVIRONMENT_GET_VARIABLE: {
        struct retro_variable *v = data;
        v->value = !strcmp(v->key, "fceumm_sndrate_hint") ? "32KHz" : NULL;
        return v->value != NULL;
    }
    case RETRO_ENVIRONMENT_SHUTDOWN:
        quit = 1;
        return true;
    default:
        return false;
    }
}

static unsigned controller(const struct pad *p)
{
    static const unsigned map[] = {
        [PAD_FACE_LEFT] = BUTTON(Y), [PAD_FACE_DOWN] = BUTTON(B),
        [PAD_FACE_RIGHT] = BUTTON(A), [PAD_FACE_UP] = BUTTON(X),
        [PAD_L1] = BUTTON(L), [PAD_R1] = BUTTON(R),
        [PAD_SELECT] = BUTTON(SELECT), [PAD_START] = BUTTON(START),
    };
    unsigned held = pad_buttons(p), bits = 0;
    for (unsigned i = 0; i < sizeof map / sizeof *map; i++)
        if (held & (1u << i))
            bits |= map[i];
    int x = pad_hat_x(p), y = pad_hat_y(p);
    if (!x && pad_has_hat(p)) {
        int v = pad_axis(p, PAD_LX);
        x = v < -16384 ? -1 : v > 16384;
    }
    if (!y && pad_has_hat(p)) {
        int v = pad_axis(p, PAD_LY);
        y = v < -16384 ? -1 : v > 16384;
    }
    if (x < 0) bits |= BUTTON(LEFT);
    if (x > 0) bits |= BUTTON(RIGHT);
    if (y < 0) bits |= BUTTON(UP);
    if (y > 0) bits |= BUTTON(DOWN);
    return bits;
}

static void keyboard(unsigned code, int value)
{
    // Linux evdev key codes. Z/X and A/S follow the two rows of face buttons.
    static const unsigned map[128] = {
        [103] = BUTTON(UP), [108] = BUTTON(DOWN),
        [105] = BUTTON(LEFT), [106] = BUTTON(RIGHT),
        [44] = BUTTON(B), [45] = BUTTON(A), [30] = BUTTON(Y), [31] = BUTTON(X),
        [16] = BUTTON(L), [17] = BUTTON(R),
        [28] = BUTTON(START), [42] = BUTTON(SELECT),
    };
    if (code >= 128 || value == 2)
        return;
    if (value && code == 1) quit = 1;
    if (code == 15) fast_forward = value != 0; // hold Tab
    if (value && code == 25) paused = !paused; // P
    if (value) keys |= map[code];
    else keys &= ~map[code];
}

static void poll_input(void)
{
    struct glass_event e;
    unsigned tapped = 0;
    while (glass_event(&screen, &e)) {
        if (e.type == 1) {
            unsigned before = keys;
            keyboard(e.code, e.value);
            tapped |= keys & ~before;
        }
    }
    buttons = keys | tapped;
    if (pad_poll(&pad)) {
        buttons |= controller(&pad);
        if (pad_button(&pad, PAD_START) && pad_button(&pad, PAD_SELECT)
                && pad_button(&pad, PAD_L1) && pad_button(&pad, PAD_R1))
            quit = 1;
    }
    if (!screen.active) {
        keys = buttons = 0;
        fast_forward = false;
    }
}

static void polled(void) {} // Input is latched once before retro_run.

static int16_t input(unsigned port, unsigned device, unsigned index, unsigned id)
{
    if (port || device != RETRO_DEVICE_JOYPAD || index)
        return 0;
    if (id == RETRO_DEVICE_ID_JOYPAD_MASK)
        return (int16_t)buttons;
    return id < 16 && (buttons & (1u << id));
}

static unsigned audio_rate, restarts;
static bool switched_back;

static int reset_stream(void)
{
    struct rp_snd_stream_start st = { audio_rate, 220, 220, 4096 };
    return ioctl(sound, RP_SND_STREAM_START, &st);
}

static void start_audio(unsigned rate)
{
    audio_rate = rate;
    sound = open("/dev/sound", O_RDWR);
    if (sound < 0 || reset_stream() < 0) {
        perror("playing silently, /dev/sound");
        if (sound >= 0) close(sound);
        sound = -1;
    }
}

static void on_switch(int active)
{
    if (!active) {
        keys = buttons = 0;
        fast_forward = false;
        if (sound >= 0) {
            close(sound);
            sound = -1;
        }
    } else {
        switched_back = true;
        if (audio_rate > 0 && sound < 0)
            start_audio(audio_rate);
    }
}

// When a frame takes longer than its sound lasts, stretch a short piece
// of the waveform. Find two similar 64-frame windows near the requested
// spacing, blend the join and repeat the intervening audio. This preserves
// pitch and the boundary with the next frame, even for stereo SNES audio.
enum { FADE = 64, MAX_PCM = 3072 };
static int16_t stretched[MAX_PCM * 2];
static unsigned dry, written, queued, extra;
static bool prime = true;

static unsigned extend(const int16_t *src, unsigned n, unsigned want)
{
    unsigned max = n - FADE;
    unsigned best = want < max ? want : max;
    if (best < FADE) best = FADE;
    unsigned score = UINT32_MAX;
    for (int shift = -80; shift <= 80; shift++) {
        int lag = (int)(want < max ? want : max) + shift;
        if (lag < FADE || lag > (int)max) continue;
        unsigned error = abs(shift)*16;
        for (unsigned j = 0; j < FADE; j += 4) {
            int i = 2*(n - FADE + j);
            error += abs(src[i] - src[i-2*lag]) + abs(src[i+1] - src[i+1-2*lag]);
            if (error >= score) break;
        }
        if (error < score) {
            best = lag;
            score = error;
        }
    }
    unsigned end = n;
    memcpy(stretched, src, n * 4);
    do {
        for (int i = 0; i < FADE*2; i++) {
            int a = src[(n-FADE)*2 + i];
            int b = src[(n-FADE-best)*2 + i];
            stretched[(end-FADE)*2 + i] = a + ((b-a)*(i/2) >> 6);
        }
        memcpy(stretched + end*2, src + (n-best)*2, best*4);
        end += best;
    } while (end + best <= MAX_PCM && end + best/2 < n + want);
    return end;
}

static size_t audio(const int16_t *pcm, size_t n)
{
    samples += n;
    if (headless) {
        for (size_t i = 0; i < 2*n; i++)
            audible += pcm[i] != 0;
        return n;
    }
    if (sound < 0 || !n || fast_forward) return n;

    struct rp_snd_stream_ctl ctl = { .op = RP_SND_STREAM_STATUS };
    if (ioctl(sound, RP_SND_STREAM_CTL, &ctl) < 0) goto failed;
    if (!prime && !ctl.queued) dry++;
    size_t count = n;
    // Prime once with silence. Never stretch a note to fill the startup
    // buffer. Normal scheduling uses the audio device as its clock.
    if (prime && n <= 1024) {
        unsigned pad = 2048;
        memset(stretched, 0, pad * 4);
        memcpy(stretched + pad*2, pcm, n * 4);
        count += pad;
        pcm = stretched;
    } else if (n >= 2*FADE && n <= 1024 && ctl.queued+n < 1024) {
        // Even omitted pictures couldn't keep up. Bridge a dropout only
        // as a last resort, well below the threshold for frame skipping.
        count = extend(pcm, n, 1280 - ctl.queued - n);
        extra += count - n;
        pcm = stretched;
    }
    prime = false;
    int64_t stalled = 0;
    bool restarted = false;
    while (count && !quit) {
        struct rp_snd_stream_write w = {
            .data_ptr = (uint32_t)(uintptr_t)pcm, .frames = count
        };
        if (ioctl(sound, RP_SND_STREAM_WRITE, &w) < 0) {
            if (errno == EINTR) continue;
            goto failed;
        }
        pcm += 2*w.frames;
        queued = w.queued;
        written += w.frames;
        count -= w.frames;
        if (w.frames) {
            stalled = 0;
            continue;
        }
        // A wedged consumer leaves a permanently full ring. START stops
        // and synchronizes the old stream before replacing its buffer.
        int64_t now = now_us();
        if (!stalled) stalled = now;
        if (now - stalled < 50000) {
            glass_sleep_ms_(1);
            continue;
        }
        if (restarted) {
            errno = ETIMEDOUT;
            goto failed;
        }
        if (reset_stream() < 0) goto failed;
        restarted = true;
        restarts++;
        stalled = 0;
        prime = true;
    }
    return n;
failed:
    perror("audio stream");
    close(sound);
    sound = -1;
    return n;
}

static void sample(int16_t left, int16_t right)
{
    int16_t pair[] = {left, right};
    audio(pair, 1);
}

static void picture(void)
{
    pictures++;
    if (headless) {
        for (int i = 0; i < WIDTH * HEIGHT; i++)
            checksum = (checksum ^ pixels[i]) * 16777619u;
    }
}

#ifdef SNES
// Used by the memory patch. Size includes padding for both header probes.
uint32_t glass_rom_capacity;
bool glass_stdin;

// Called before the core applies any cartridge-specific modifications.
// The split template stores the fourth MiB separately in read-only memory.
bool glass_snes_header(const uint8_t *h, bool hirom, size_t bytes, bool split)
{
    if (bytes < (hirom ? 65536u : 32768u) || bytes > 0x300000 ||
        !(h[0x3d] & 0x80) || (h[0x15] & ~0x10) != (hirom ? 0x21 : 0x20))
        return false;
    if (h[0x18] > (bytes > 0x200000 ? 5 : 7)) return false;
    if (split && (!hirom || bytes != 0x300000 || h[0x17] != 12))
        return false;
    if (h[0x16] <= 2) return true; // Plain ROM, RAM or battery backup
    // Preserve DSP-1/2 support. The core has no DSP-3/4 handlers.
    if (split) return false;
    if (h[0x16] == 3) return h[0x15] != 0x30;
    return h[0x16] == 5 && !(h[0x15] == 0x30 && h[0x1a] == 0xb2);
}

extern void snes_scratch(uint8_t *base, size_t size);

// Convert two RGB565 pixels to RGB332 in parallel, then pack the bytes.
static inline unsigned pair332(uint32_t c)
{
    uint32_t p = (c & 0xe000e000u) | ((c & 0x07000700u) << 2)
               | ((c & 0x00180018u) << 5);
    return (uint16_t)((p >> 8) | (p >> 16));
}

uint8_t *snes_output(unsigned y, unsigned h)
{
    static unsigned old_h;
    if (!h || h > HEIGHT || y >= h) return NULL;
    if (old_h != h) {
        memset(pixels, 0, WIDTH * HEIGHT);
        old_h = h;
    }
    return pixels + (y + (HEIGHT-h)/2)*WIDTH + (WIDTH-256)/2;
}

// The core flushes complete rows before reusing its colour and depth planes.
void snes_rows(const uint16_t *src, unsigned y, unsigned n, unsigned h, unsigned step)
{
    uint8_t *dst = snes_output(y, h);
    if (!dst) return;
    for (; n && y < h; n--, y++, src += 256 * step, dst += WIDTH) {
        if (step == 1) {
            #pragma GCC unroll 4
            for (int x = 0; x < 256; x += 4) {
                uint32_t a, b, four;
                memcpy(&a, src+x, 4);
                memcpy(&b, src+x+2, 4);
                four = pair332(a) | (pair332(b) << 16);
                memcpy(dst+x, &four, 4);
            }
            continue;
        }
        for (int x = 0; x < 256; x += 4) {
            uint32_t a = src[2*x] | ((uint32_t)src[2*x+2] << 16);
            uint32_t b = src[2*x+4] | ((uint32_t)src[2*x+6] << 16);
            uint32_t four = pair332(a) | (pair332(b) << 16);
            memcpy(dst+x, &four, 4);
        }
    }
}

static void video(const void *data, unsigned w, unsigned h, size_t pitch)
{
    (void)w;
    (void)h;
    (void)pitch;
    if (data) picture();
}

#else
// Large cartridge-specific tables live only for this cartridge/process.
void *mapper_alloc(size_t size)
{
    void *p = calloc(1, size);
    if (!p) {
        perror("mapper RAM");
        exit(1);
    }
    return p;
}

// FCEUmm supplies 64 colours per emphasis setting. Map up to four distinct
// banks in a frame to Glass, using the normal bank for any excess.
void nes_frame(const uint8_t *src, const uint8_t *emphasis, const uint32_t *rgb)
{
    int bank[8] = {0,-1,-1,-1,-1,-1,-1,-1};
    int used = 1;
    for (unsigned y = 0; y < HEIGHT; y++, src += 256, emphasis++) {
        unsigned e = *emphasis & 7;
        if (bank[e] < 0) bank[e] = used < 4 ? used++ : 0;
        uint32_t mask = bank[e] * 0x40404040u;
        uint8_t *dst = pixels + y*WIDTH + 32;
        #pragma GCC unroll 4
        for (int x = 0; x < 256; x += 4) {
            uint32_t four;
            memcpy(&four, src+x, 4);
            four = (four & 0x3f3f3f3fu) | mask;
            memcpy(dst+x, &four, 4);
        }
    }
    for (int e = 0; e < 8; e++) {
        if (e && bank[e] <= 0) continue;
        for (int x = 0; x < 64; x++) {
            unsigned c = rgb[256 + e*64 + x];
            uint8_t *p = palette + 3*(bank[e]*64 + x);
            p[0] = c >> 8 & 248;
            p[1] = c >> 3 & 252;
            p[2] = c << 3;
        }
    }
    if (!headless) glass_palette(&screen, palette);
    picture();
}

static void video(const void *data, unsigned w, unsigned h, size_t pitch)
{
    (void)data; (void)w; (void)h; (void)pitch;
}
#endif

static char *save_path;
static void *sram;
static size_t save_size;

static bool read_save(const char *path)
{
    save_size = retro_get_memory_size(RETRO_MEMORY_SAVE_RAM);
    sram = retro_get_memory_data(RETRO_MEMORY_SAVE_RAM);
    if (!save_size) return true;
    if (!sram) return false;
    save_path = malloc(strlen(path) + sizeof ".srm");
    if (!save_path) return false;
    strcpy(save_path, path);
    strcat(save_path, ".srm");
    FILE *f = fopen(save_path, "rb");
    if (!f) return errno == ENOENT;
    bool ok = fread(sram, 1, save_size, f) == save_size && fgetc(f) == EOF && !ferror(f);
    fclose(f);
    return ok;
}

static bool write_save(void)
{
    if (!save_path) return true;
    // An interrupted save may leave its temporary file behind. Each
    // attempt owns a fresh name in the same directory as the final save.
    char *temp = malloc(strlen(save_path) + sizeof ".XXXXXX");
    if (!temp) return false;
    strcpy(temp, save_path);
    strcat(temp, ".XXXXXX");
    int fd = mkstemp(temp);
    if (fd < 0) {
        free(temp);
        return false;
    }
    size_t pos = 0;
    while (pos < save_size) {
        ssize_t n = write(fd, (const uint8_t *)sram + pos, save_size - pos);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) break;
        pos += n;
    }
    bool ok = pos == save_size && fsync(fd) == 0;
    if (close(fd)) ok = false;
    if (ok) ok = rename(temp, save_path) == 0;
    if (!ok) unlink(temp);
    else {
        // Persist the directory entry before reporting a clean exit.
        char *slash = strrchr(temp, '/');
        if (slash) *slash = 0;
        int dir = open(slash ? (*temp ? temp : "/") : ".", O_RDONLY | O_DIRECTORY);
        ok = dir >= 0 && fsync(dir) == 0;
        if (dir >= 0) close(dir);
    }
    free(temp);
    return ok;
}

static bool inspect(const char *path, struct retro_game_info *game)
{
    struct stat st;
#ifdef SNES
    if (glass_stdin) {
        game->path = path;
        game->size = glass_rom_capacity;
        return true;
    }
#endif
    if (stat(path, &st) || !S_ISREG(st.st_mode)) return false;
    game->path = path;
    game->size = st.st_size;
#ifdef SNES
    size_t header = game->size & 8191;
    if ((header != 0 && header != 512) || game->size < 32768 || game->size > 0x300200)
        return false;
    glass_rom_capacity = (game->size - header + 65535) & ~65535u;
#else
    uint8_t h[16];
    FILE *f = fopen(path, "rb");
    if (!f) return false;
    size_t n = fread(h, 1, sizeof h, f);
    fclose(f);
    if (n != sizeof h || memcmp(h, "NES\032", 4)) return false;
    unsigned mapper = (h[6] >> 4) | (h[7] & 240);
    if ((h[7] & 12) == 8) mapper |= (h[8] & 15) << 8;
    else if (16u + (h[6] & 4 ? 512 : 0) + h[4]*16384u + h[5]*8192u > game->size)
        return false;
    printf("iNES header mapper %u\n", mapper);
#endif
    return true;
}

static bool play(unsigned limit, unsigned rate, int period, bool mute)
{
    if (headless) {
        pixels = calloc(WIDTH, HEIGHT);
        if (!pixels) return false;
    } else {
        if (glass_open_format(&screen, GLASS_320x240x8, GLASS_KEEP_SIGNALS))
            return false;
        screen.on_switch = on_switch;
        screen.quit = &quit;
        pad_init(&pad);
        pixels = glass_canvas(&screen);
#ifdef SNES
        if (screen.active && !screen.flips)
            snes_scratch(pixels + WIDTH * HEIGHT, SCRATCH_SIZE);
        memset(pixels, 0, WIDTH * HEIGHT);
        for (int i = 0; i < 256; i++) {
            palette[3*i] = (i >> 5)*255/7;
            palette[3*i+1] = ((i >> 2)&7)*255/7;
            palette[3*i+2] = (i&3)*85;
        }
        glass_palette(&screen, palette);
#else
        memset(pixels, 0x0f, WIDTH * HEIGHT); // NES black in the side margins
#endif
        if (!mute) {
            audio_rate = rate;
            if (screen.active)
                start_audio(rate);
        }
    }

#ifndef SNES
    // In single-buffer tall mode, the unused half before the palette
    // is SRAM. Use it for the PPU's intermediate rows while we own Glass.
    extern uint8_t *XBuf;
    extern unsigned extrascanlines;
    uint8_t *normal = XBuf;
    _Static_assert(256 * (256 + 8) <= SCRATCH_SIZE, "PPU buffer exceeds Glass SRAM");
    bool scratch = !headless && !screen.flips && !extrascanlines;
#endif
    int64_t start = now_us(), next = start;
    int skipped = 0;
    bool was_fast = false;
    while (!quit && (!limit || frames < limit)) {
        if (!headless) {
            pixels = glass_present(&screen);
            if (switched_back) {
                switched_back = false;
                prime = true;
                next = now_us();
#ifdef SNES
                // A console switch can overwrite the decoded tiles in SRAM.
                if (screen.active && !screen.flips)
                    snes_scratch(pixels + WIDTH * HEIGHT, SCRATCH_SIZE);
#endif
            }
            poll_input();
            if (fast_forward) {
                render = frames % 12 == 0;
            } else if (was_fast) {
                render = prime = true;
                skipped = 0;
                next = now_us();
            }
            was_fast = fast_forward;
            if (!screen.active || paused) {
                glass_sleep_ms_(20);
                prime = true;
                next = now_us();
                continue;
            }
        }
#ifndef SNES
        if (scratch) XBuf = pixels + WIDTH * HEIGHT;
#endif
        retro_run();
#ifndef SNES
        if (scratch) XBuf = normal;
#endif
        frames++;
        if (headless || fast_forward) continue;

        if (sound >= 0) {
            // Keep the core at its own sample rate. Spend spare queue
            // time on video, reserving two to three frames for jitter.
            render = queued >= 2112 || skipped >= 6;
            skipped = render ? 0 : skipped+1;
            if (queued > 3200)
                glass_sleep_ms_((queued - 3072) * 1000 / rate);
            continue;
        }

        // Drop rendering when late, never input, CPU or audio. Limit the
        // catch-up interval so a slow game still produces regular frames.
        next += period;
        int64_t left = next - now_us();
        if (left > 0) {
            struct timespec delay = {0, left * 1000};
            nanosleep(&delay, NULL);
        }
        render = left > -period/2 || skipped == 3;
        skipped = render ? 0 : skipped+1;
        if (left < -period*3) next = now_us();
    }
    int64_t elapsed = now_us() - start;
    if (sound >= 0) close(sound);
#ifdef SNES
    // Restore the heap-owned tile cache before the core frees it.
    if (!headless) snes_scratch(NULL, 0);
#endif
    if (headless) free(pixels);
    else glass_close(&screen);
    printf("%u frames, %u pictures, %u stereo samples at %u Hz, %ld ms\n",
           frames, pictures, samples, rate, (long)(elapsed/1000));
    if (written) printf("%u PCM frames written, %u stretched, %u empty queue readings\n",
                        written, extra, dry);
    if (restarts) printf("%u audio stream restarts\n", restarts);
    if (headless)
        printf("video %08x, %u nonzero audio values\n", checksum, audible);
    return !limit || (frames == limit && pictures && samples);
}

int main(int argc, char **argv)
{
    bool mute = false;
    unsigned limit = 0;
    int i = 1;
    while (i < argc && argv[i][0] == '-') {
        if (!strcmp(argv[i], "--mute")) mute = true;
#ifdef SNES
        else if (!strcmp(argv[i], "--stdin-size") && i+1 < argc) {
            char *end;
            unsigned long n = strtoul(argv[++i], &end, 10);
            if (*end || n < 65536 || n > 0x300000 || (n & 65535)) goto usage;
            glass_stdin = true;
            glass_rom_capacity = n;
        }
#endif
        else if (!strcmp(argv[i], "--headless")) headless = true;
        else if (!strcmp(argv[i], "--frames") && i+1 < argc) {
            char *end;
            long n = strtol(argv[++i], &end, 10);
            if (*end || n <= 0 || n > 1000000) goto usage;
            limit = n;
        } else goto usage;
        i++;
    }
    if (i+1 != argc || (headless && !limit)) {
usage:
        fprintf(stderr, "usage: %s [--mute] [--headless --frames N | --frames N] "
#ifdef SNES
                        "[--stdin-size BYTES] "
#endif
                        "ROM\n", argv[0]);
        return 2;
    }
    struct retro_game_info game = {0};
    if (!inspect(argv[i], &game)) {
        fprintf(stderr, "%s: unreadable, invalid or unsupported ROM size\n", argv[i]);
        return 1;
    }
    signal(SIGINT, stop);
    signal(SIGHUP, stop);
    signal(SIGTERM, stop);
    retro_set_environment(environment);
    retro_set_video_refresh(video);
    retro_set_audio_sample(sample);
    retro_set_audio_sample_batch(audio);
    retro_set_input_poll(polled);
    retro_set_input_state(input);
    retro_init();
    if (!retro_load_game(&game)) {
        fprintf(stderr, "%s: core could not load cartridge\n", game.path);
        retro_deinit();
        return 1;
    }
    struct retro_system_av_info av = {0};
    retro_get_system_av_info(&av);
    bool ok = false;
    if (!limit && !read_save(game.path))
        fprintf(stderr, "Cannot read save RAM, leaving the save untouched\n");
    else if (av.timing.fps > 0 && av.timing.sample_rate > 0) {
        ok = play(limit, av.timing.sample_rate, 1000000.0 / av.timing.fps + 0.5, mute);
        if (ok && !limit && !write_save()) {
            fprintf(stderr, "Could not save %s\n", save_path);
            ok = false;
        }
    }
    free(save_path);
    retro_unload_game();
    retro_deinit();
    return !ok;
}
