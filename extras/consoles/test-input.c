// SPDX-License-Identifier: MIT
// Link with --gc-sections so no emulator or devices are required.
#define SNES
#define main player_main
#include "player.c"
#undef main
#include <assert.h>

static void test_headers(void)
{
    uint8_t h[64] = {0};
    h[0x15] = 0x20;
    assert(!glass_snes_header(h, false, 32768, false)); // no reset vector
    h[0x3d] = 0x80;
    assert(glass_snes_header(h, false, 32768, false));
    assert(!glass_snes_header(h, true, 32768, false));
    h[0x15] = 0x25;
    assert(!glass_snes_header(h, false, 0x300000, false)); // extended
    h[0x15] = 0x31;
    h[0x16] = 0x13;
    assert(!glass_snes_header(h, true, 0x100000, false)); // Super FX
    h[0x16] = 2;
    h[0x18] = 6;
    assert(glass_snes_header(h, true, 0x200000, false));
    assert(!glass_snes_header(h, true, 0x300000, false)); // SRAM too large
    h[0x18] = 5;
    assert(!glass_snes_header(h, true, 0x300000, true));
    h[0x17] = 12;
    assert(glass_snes_header(h, true, 0x300000, true));
    assert(!glass_snes_header(h, true, 0x200000, true));
}

static void test_save(void)
{
    char dir[] = "./save-test.XXXXXX";
    assert(mkdtemp(dir));
    char path[80], stale[84];
    snprintf(path, sizeof path, "%s/game.srm", dir);
    snprintf(stale, sizeof stale, "%s.new", path);
    save_path = path;
    save_size = 3;
    sram = "old";
    assert(write_save());
    // Simulate a power loss during a previous save. Keep the remnant
    // intact, and check that subsequent saves can replace the old file.
    int fd = open(stale, O_CREAT | O_EXCL | O_WRONLY, 0600);
    assert(fd >= 0 && !close(fd));
    sram = "new";
    assert(write_save());
    assert(write_save());
    FILE *f = fopen(path, "rb");
    char data[3];
    assert(f && fread(data, 1, sizeof data, f) == 3 && fgetc(f) == EOF);
    assert(!memcmp(data, "new", 3) && !fclose(f));
    assert(!unlink(stale) && !unlink(path) && !rmdir(dir));
    save_path = NULL;
    sram = NULL;
    save_size = 0;
}

int main(void)
{
    test_headers();
    test_save();
    // Check every RGB565 value in each half of the parallel converter.
    for (unsigned a = 0; a < 65536; a++) {
        unsigned b = 65535 - a;
        unsigned lo = ((a >> 8) & 224) | ((a >> 6) & 28) | ((a >> 3) & 3);
        unsigned hi = ((b >> 8) & 224) | ((b >> 6) & 28) | ((b >> 3) & 3);
        assert(pair332(a | (b << 16)) == (lo | (hi << 8)));
    }
    static uint8_t canvas[WIDTH * HEIGHT];
    static uint16_t rows[512 * 2];
    pixels = canvas;
    rows[0] = rows[3] = rows[512 + 510] = 0xffff;
    snes_rows(rows, 23, 2, 224, 2);
    assert(canvas[31 * WIDTH + 32] == 255);
    assert(canvas[31 * WIDTH + 33] == 0);
    assert(canvas[32 * WIDTH + 287] == 255);
    assert(canvas[32 * WIDTH + 288] == 0);

    int16_t wave[2 * 532];
    for (int i = 0; i < 532; i++) {
        wave[i*2] = (i % 128) * 150;
        wave[i*2+1] = -wave[i*2];
    }
    unsigned n = extend(wave, 532, 128);
    assert(n == 660);
    for (unsigned i = 0; i < 2*n; i++)
        assert(stretched[i] == wave[i % 256]);
    n = extend(wave, 532, 3000);
    assert(n <= MAX_PCM && n > 2000);
    assert(!memcmp(stretched + (n-FADE)*2, wave + (532-FADE)*2, FADE*4));

    struct pad p = {0};
    p.has = 1u << PAD_ABS_X_ | 1u << PAD_ABS_HAT0X_;
    p.max[PAD_ABS_X_] = 255;
    p.raw[PAD_ABS_X_] = 128;
    assert(controller(&p) == 0); // slight drift at rest
    p.raw[PAD_ABS_X_] = 240;
    p.buttons = 1u << PAD_FACE_DOWN | 1u << PAD_R1;
    assert(controller(&p) == (BUTTON(RIGHT) | BUTTON(B) | BUTTON(R)));
    p.raw[PAD_ABS_HAT0X_] = -1;
    assert(controller(&p) == (BUTTON(LEFT) | BUTTON(B) | BUTTON(R)));
    keyboard(28, 1);
    keyboard(45, 1);
    keyboard(28, 0);
    buttons = keys | controller(&p);
    assert(input(0, RETRO_DEVICE_JOYPAD, 0, RETRO_DEVICE_ID_JOYPAD_MASK)
           == (BUTTON(A) | BUTTON(LEFT) | BUTTON(B) | BUTTON(R)));
    assert(input(0, RETRO_DEVICE_JOYPAD, 0, RETRO_DEVICE_ID_JOYPAD_A));
    assert(!input(1, RETRO_DEVICE_JOYPAD, 0, RETRO_DEVICE_ID_JOYPAD_A));
    keyboard(15, 1);
    assert(fast_forward);
    keyboard(15, 0);
    assert(!fast_forward);
    keyboard(25, 1);
    keyboard(25, 2);
    assert(paused);
    keyboard(1, 1);
    assert(quit);
}
