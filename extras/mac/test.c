/* SPDX-License-Identifier: GPL-2.0-only */
#include <assert.h>
#include "../lib/glass.h"
#include "../lib/rp2350-sound.h"

/* Exercise the actual stream requests without needing the board. */
static int busy, starts, writes;
static struct rp_snd_stream_write last_write;

static int test_open(const char *path, int flags)
{
    if (strcmp(path, "/dev/sound"))
        return open(path, flags);
    if (busy) {
        errno = EBUSY;
        return -1;
    }
    return open("/dev/null", flags);
}

static int test_ioctl(int fd, unsigned long request, void *arg)
{
    assert(fcntl(fd, F_GETFD) >= 0);
    if (request == RP_SND_STREAM_START) {
        struct rp_snd_stream_start *s = arg;
        assert(s->rate_hz == 22255 && s->vol_l && s->vol_l == s->vol_r);
        assert(s->buf_frames >= 740);
        ++starts;
    } else {
        assert(request == RP_SND_STREAM_WRITE);
        last_write = *(struct rp_snd_stream_write *)arg;
        ++writes;
    }
    return 0;
}

#define open test_open
#define ioctl test_ioctl
#define main mac_main
#include "mac.c"
#undef main
#undef ioctl
#undef open

#include "m68k.h"
#include "cpu_cb.h"
#include "b2_macos_util.h"

/* Poll the original keyboard through the VIA shift register. */
static int inquiry(void)
{
    via_write(11 << 9, 0x1c);
    via_write(10 << 9, 0x10);
    via_write(13 << 9, 4);
    via_write(11 << 9, 0x0c);
    assert(!umac_loop() && !umac_loop());
    return via_read(10 << 9);
}

static void peripherals(void)
{
    key(KEY_LEFTCTRL, 1);
    key(KEY_LEFTMETA, 1);
    key(KEY_A, 1);
    key(KEY_A, 0);
    key(KEY_LEFTCTRL, 0);
    key(KEY_LEFTMETA, 0);
    assert(inquiry() == 0x6f && inquiry() == 1 && inquiry() == 0x81);
    assert(inquiry() == 0xef && inquiry() == 0x7b);

    /* Fill the queue with Command down and 127 A edges. The final
     * A up and the Command up on VT release must both reach the Mac. */
    key(KEY_LEFTCTRL, 1);
    for (int i = 0; i < 64; i++) {
        key(KEY_A, 1);
        key(KEY_A, 0);
    }

    /* Feed a left click through the board's 16-byte evdev layout. */
    int events[2];
    assert(!pipe(events));
    screen.in[0] = events[0];
    screen.nin = screen.active = 1;
    uint32_t click[] = {0, 0, EV_KEY | (BTN_LEFT << 16), 1};
    assert(write(events[1], click, sizeof click) == sizeof click);
    close(events[1]);
    input();
    assert(!(via_read(0) & 8));
    int fd_sound = sound = dup(events[0]);
    assert(fd_sound >= 0);
    glass_release_ = 1;
    screen.tty = -1;
    screen.on_switch = on_switch;
    input();
    assert(!screen.active && !screen.nin && (via_read(0) & 8));
    assert(sound < 0 && fcntl(fd_sound, F_GETFD) == -1 && errno == EBADF);
    assert(fcntl(events[0], F_GETFD) == -1 && errno == EBADF);
    assert(inquiry() == 0x6f);
    for (int i = 0; i < 63; i++)
        assert(inquiry() == 1 && inquiry() == 0x81);
    assert(inquiry() == 1);
    int up1 = inquiry(), up2 = inquiry();
    assert((up1 == 0x81 && up2 == 0xef) || (up1 == 0xef && up2 == 0x81));
    assert(inquiry() == 0x7b);

    /* A temporary disk through the guest's .Sony driver hooks. */
    char path[] = "floppy-XXXXXX";
    int fd = mkstemp(path);
    assert(fd >= 0 && write(fd, "LK", 2) == 2 && !ftruncate(fd, 409600));
    close(fd);
    enum { pb = 0x1000, dce = 0x1100, status = 0x1200, buffer = 0x2000 };
    for (int writable = 0; writable <= 1; writable++) {
        assert(!open_disk(path, writable));
        disc_init(drives);
        m68k_set_reg(M68K_REG_A0, pb);
        m68k_set_reg(M68K_REG_A1, dce);
        m68k_set_reg(M68K_REG_A2, RAM_SIZE - 1);
        assert(!disc_pv_hook(0) && (int)m68k_get_reg(NULL, M68K_REG_D0) == paramErr);
        m68k_set_reg(M68K_REG_A2, status);
        RAM_WR32(0x308 + qHead, status + dsQLink);
        RAM_WR32(status + dsQLink, status + dsQLink);
        RAM_WR16(status + dsQDrive, 2);
        assert(!disc_pv_hook(0) && (int)m68k_get_reg(NULL, M68K_REG_D0) == paramErr);
        RAM_WR32(0x308 + qHead, 0);
        RAM_WR32(status + dsQLink, 0);
        assert(!disc_pv_hook(0) && !m68k_get_reg(NULL, M68K_REG_D0));
        m68k_set_reg(M68K_REG_A0, RAM_SIZE - 1);
        for (int op = 1; op <= 3; op++)
            assert(!disc_pv_hook(op) && (int)m68k_get_reg(NULL, M68K_REG_D0) == paramErr);
        m68k_set_reg(M68K_REG_A0, pb);
        RAM_WR16(pb + ioVRefNum, 1);
        RAM_WR16(pb + csCode, 6);
        RAM_WR16(pb + csParam, 1);
        RAM_WR32(pb + csParam + 2, RAM_SIZE - 4);
        assert(!disc_pv_hook(3) && (int)m68k_get_reg(NULL, M68K_REG_D0) == paramErr);
        RAM_WR32(pb + ioReqCount, 512);
        RAM_WR32(pb + ioBuffer, RAM_SIZE - 256);
        assert(!disc_pv_hook(1) && (int)m68k_get_reg(NULL, M68K_REG_D0) == paramErr);
        RAM_WR32(pb + ioBuffer, buffer);
        RAM_WR16(pb + ioTrap, aRdCmd);
        umac_dirty = 0;
        assert(!disc_pv_hook(1) && !m68k_get_reg(NULL, M68K_REG_D0));
        assert(!umac_dirty);
        assert(!memcmp(ram + buffer, "LK", 2) && RAM_RD32(pb + ioActCount) == 512);
        assert(RAM_RD32(dce + dCtlPosition) == 512);
        RAM_WR16(pb + ioTrap, aWrCmd);
        assert(!disc_pv_hook(1));
        assert((int)m68k_get_reg(NULL, M68K_REG_D0) == (writable ? 0 : wPrErr));
        uint8_t sig[2];
        assert(!read_disk(&disk, sig, 512, 2));
        assert(!memcmp(sig, writable ? "LK" : "\0\0", 2));
        /* The disk driver can write the display without a CPU store. */
        RAM_WR32(dce + dCtlPosition, 0);
        RAM_WR32(pb + ioBuffer, umac_get_fb_offset() - 256);
        RAM_WR16(pb + ioTrap, aRdCmd);
        assert(!disc_pv_hook(1) && !m68k_get_reg(NULL, M68K_REG_D0));
        assert(umac_dirty == FB_ALL);
        close(disk);
    }
    unlink(path);
    puts("mac: keyboard queue, mouse and read-only/writable disk passed");
}

static void check_page(struct glass *g, unsigned depth)
{
    const uint8_t *src = ram + umac_get_fb_offset();
    const uint8_t *dst = glass_fb_(g, !g->back);
    for (unsigned i = 0; i < 38400; ++i) {
        if (depth == 1)
            assert(dst[i] == src[i]);
        else
            assert(!memcmp(dst + i * 2, &expanded[src[i]], 2));
    }
}

static void video_writes(struct glass *g, unsigned depth)
{
    unsigned fb = RAM_HIGH_ADDR + umac_get_fb_offset();
    glass_wr_(g, GLASS_SHOWN_AT_OFF_, 0);
    present(g);
    assert(g->back); /* No flip on an idle desktop. */

    /* Cross the start and end, then every band boundary. Check both
     * pages with writes between flips and while a flip is pending. */
    cpu_write_word(fb - 1, 0x12ef);
    cpu_write_long(fb + 38400 - 2, 0x13572468);
    present(g);
    assert(!g->back);
    check_page(g, depth);
    for (int i = 1; i < FB_BANDS; ++i) {
        cpu_write_long(fb + i * FB_BAND - 2, 0x76543210 + i);
        cpu_write_byte(fb + i * FB_BAND + 50, i);
        unsigned back = g->back;
        present(g);
        assert(back == g->back);
        glass_wr_(g, GLASS_SHOWN_AT_OFF_, glass_rd_(g, GLASS_SHOW_AT_OFF_));
        present(g);
        assert(back != g->back);
        check_page(g, depth);
    }
    glass_wr_(g, GLASS_SHOWN_AT_OFF_, glass_rd_(g, GLASS_SHOW_AT_OFF_));
    present(g);
    check_page(g, depth);
    assert(!memcmp(glass_fb_(g, 0), glass_fb_(g, 1), g->bytes));
    printf("mac: %u-bit partial updates match every pixel on both pages\n", depth);
}

static void video(int depth)
{
    static uint32_t area[GLASS_MAP_ / 4];
    memset(area, 0, sizeof area);
    struct glass g = { .area = area, .tty = -1 };
    assert(!glass_format_(&g, GLASS_640x480x1));
    glass_wr_(&g, GLASS_SIZE_OFF_, 640 | 480 << 16);
    glass_wr_(&g, GLASS_FEATURES_OFF_, GLASS_FEATURE_FLIP_ |
              (depth == 1 ? GLASS_FEATURE_DEPTH1_ : 0));
    if (depth == 2)
        assert(glass_select_format_(&g, 0) < 0 && g.format == GLASS_640x480x1);
    assert(!glass_select_format_(&g, GLASS_ALLOW_DEPTH2));
    assert(g.format == (unsigned)depth && g.stride == 80 * depth);
    assert(g.bytes == 38400 * depth && g.flips);
    g.away = malloc(g.bytes);
    assert(g.away);
    g.active = 1;
    init_video(&g);
    assert(g.pal[0] == 0x0000ffff && !g.pal[1]);
    assert(glass_rd_(&g, GLASS_FB_FORMAT_OFF_) == g.format);
    present(&g);
    present(&g); /* still waiting for page 1, page 0 must stay black */
    assert(glass_canvas(&g)[depth] == 0xff);
    uint8_t *pixels = glass_fb_(&g, 1);
    assert(!g.back && glass_rd_(&g, GLASS_SHOW_AT_OFF_) == g.bytes);
    if (depth == 1) {
        assert(replay_page_matches(glass_fb_(&g, 0), g.back));
        pixels[PAGE_BYTES - 1] ^= 1;
        assert(!replay_page_matches(glass_fb_(&g, 0), g.back));
        pixels[PAGE_BYTES - 1] ^= 1;
    }
    for (int y = 0; y < 480; ++y)
        for (int x = 0; x < 640; ++x) {
            int black = ((x - y) & 15) < 8;
            int bit = x * depth, mask = (1 << depth) - 1;
            int pixel = pixels[y * g.stride + bit / 8] >> (8 - depth - bit % 8);
            assert((pixel & mask) == (black ? mask : 0));
        }
    glass_wr_(&g, GLASS_SHOWN_AT_OFF_, g.bytes);
    present(&g);
    assert(g.back && glass_rd_(&g, GLASS_SHOW_AT_OFF_) == 0);
    assert(!memcmp(pixels, glass_fb_(&g, 0), g.bytes));
    if (depth == 1) {
        pixels[0] ^= 1; /* corrupt only the unused page */
        assert(replay_page_matches(glass_fb_(&g, 0), g.back));
        pixels[0] ^= 1;
    }
    video_writes(&g, depth);
    glass_away_(&g);
    memset(glass_fb_(&g, 0), 0, 2 * g.bytes);
    present(&g);
    assert(!glass_rd_(&g, GLASS_FB_));
    glass_take_(&g);
    assert(g.back && !memcmp(glass_fb_(&g, 0), g.away, g.bytes));
    assert(!memcmp(glass_fb_(&g, 1), g.away, g.bytes));
    assert(glass_rd_(&g, GLASS_PALETTE_OFF_) == 0xffff);
    if (depth == 1) {
        screen = g;
        peripherals();
    }
    free(g.away);
    printf("mac: %dx%d, %d-bit pattern, palette and flips passed\n", DISP_WIDTH, DISP_HEIGHT, depth);
}

/* Shift a byte MSB first over the Plus clock's serial port. */
static uint8_t rtc_byte(uint8_t byte, int reading)
{
    uint8_t reply = 0;
    via_write(2 << 9, reading ? 0x86 : 0x87);
    for (int i = 7; i >= 0; --i) {
        int data = (byte >> i) & 1;
        via_write(0, data);
        via_write(0, data | 2);
        reply = (reply << 1) | (via_read(0) & 1);
    }
    return reply;
}

static void sound_settings(void)
{
    via_write(0, 7);
    rtc_byte(0x35, 0);
    rtc_byte(0x55, 0); /* unlock */
    via_write(0, 7);
    rtc_byte(0x21, 0);
    rtc_byte(7, 0); /* speaker volume */
    via_write(0, 7);
    rtc_byte(0x3b, 0);
    rtc_byte(0xf4, 0);
    rtc_byte(3, 0); /* alert ID */
    via_write(0, 7);
    rtc_byte(0x35, 0);
    rtc_byte(0xd5, 0); /* lock */
    via_write(0, 7);
    rtc_byte(0x21, 0);
    rtc_byte(0, 0); /* ignored */
    via_write(0, 7);
    rtc_byte(0xa1, 0);
    assert(rtc_byte(0, 1) == 7);
    via_write(0, 7);
    rtc_byte(0xbb, 0);
    rtc_byte(0xf4, 0);
    assert(rtc_byte(0, 1) == 3);
    via_write(0, 7);
    puts("mac: speaker volume and alert ID round-trip through parameter RAM passed");
}

/* System 6 arms short timers while starting a sound. The CPU must
 * dispatch the interrupt before the next millisecond of input polling. */
static void timer_dispatch(void)
{
    WRITE_LONG(rom, 25 * 4, ROM_ADDR + 0x100); /* level 1 autovector */
    WRITE_WORD(rom, 0x100, 0x705a);            /* moveq #$5a,d0 */
    WRITE_WORD(rom, 0x102, 0x60fe);            /* bra.s . */
    m68k_set_reg(M68K_REG_D0, 0);
    m68k_set_reg(M68K_REG_SR, 0x2000);
    via_write(14 << 9, 0xa0);
    via_write(8 << 9, 26);
    via_write(9 << 9, 0);
    assert(!umac_loop());
    assert(m68k_get_reg(NULL, M68K_REG_D0) == 0x5a);
    via_read(8 << 9);
    puts("mac: short Timer 2 interrupt dispatched within one input poll");
}

static void cpu_memory(void)
{
    /* A tagged 24-bit address, a bank crossing and two different mirrors. */
    WRITE_WORD(rom, ROM_SIZE - 2, 0xabcd);
    assert(cpu_read_long(ROM_ADDR + ROM_SIZE - 2) == (0xabcd0000u | READ_WORD(rom, 0)));
    assert(cpu_read_instr_word(ROM_SIZE - 2) == 0xabcd);
    cpu_write_long(RAM_HIGH_ADDR + ROM_SIZE - 2, 0x12345678);
    via_write(1 << 9, 0);
    assert(cpu_read_instr_word(ROM_SIZE - 2) == 0x1234);
    assert(cpu_read_long(0xef000000u + ROM_SIZE - 2) == 0x12345678);
    assert(cpu_read_instr_word(ROM_ADDR + 2 * ROM_SIZE - 2) == 0xabcd);
    cpu_write_long(RAM_SIZE - 2, 0x56789abc);
    assert(cpu_read_word(RAM_HIGH_ADDR) == 0x9abc);
    assert(cpu_read_long(RAM_SIZE - 2) == 0x56789abc);
    via_write(1 << 9, 0x10);
    assert(cpu_read_instr_word(ROM_SIZE - 2) == 0xabcd);
    puts("mac: overlay, bank crossings and RAM/ROM mirrors passed");
}

static void code_cache(void)
{
    static uint32_t storage[GLASS_MAP_ / 4];
    uint8_t *cache = (uint8_t *)storage + CACHE_OFFSET;
    struct glass saved = screen;
    screen = (struct glass){.area = storage, .format = GLASS_640x480x1, .active = 1};
    WRITE_WORD(rom, 0x1234, 0x1357);
    WRITE_WORD(rom, 9 * 8192 + 42, 0x2468);
    screen_cache(1);
    assert(READ_WORD(cache, 0x1234) == 0x1357);
    assert(READ_WORD(cache, 3 * 8192 + 42) == 0x2468);
    /* Make the cached copy distinguishable from the backing ROM. */
    WRITE_WORD(cache, 0x1234, 0x5432);
    assert(cpu_read_instr_word(0x1234) == 0x5432);
    via_write(1 << 9, 0);
    assert(cpu_read_instr_word(ROM_ADDR + ROM_SIZE + 0x1234) == 0x5432);
    via_write(1 << 9, 0x10);
    screen_cache(0);
    assert(READ_WORD(cache, 0x1234) == 0);
    memset(cache, 0x77, ROM_CACHE_BYTES);
    assert(cpu_read_instr_word(ROM_ADDR + 0x1234) == 0x1357);
    screen_cache(1);
    assert(READ_WORD(cache, 0x1234) == 0x1357);
    screen_cache(0);
    screen.format = GLASS_640x480x2;
    screen_cache(1);
    assert(READ_WORD(cache, 0x1234) == 0);
    screen = saved;
    puts("mac: one-bit ROM cache, overlay and console handoff passed");
}

static void cpu_delay(void)
{
    /* Compare a batched DBRA D0,* with single stepping at each possible
     * slice boundary. This build charges 8-2 cycles taken and 8+2 on exit. */
    unsigned pc = ROM_ADDR + 0x200;
    WRITE_WORD(rom, 0x200, 0x51c8);
    WRITE_WORD(rom, 0x202, 0xfffe);
    m68k_set_reg(M68K_REG_SR, 0x271f);
    for (int budget = 1; budget <= 128; ++budget) {
        unsigned taken = (budget + 5) / 6;
        m68k_set_reg(M68K_REG_PC, pc);
        m68k_set_reg(M68K_REG_D0, 0x7abcffff);
        assert(m68k_execute(budget) == (int)taken * 6);
        assert(m68k_get_reg(NULL, M68K_REG_D0) == 0x7abcffff - taken);
        assert(m68k_get_reg(NULL, M68K_REG_PC) == pc);
        assert(m68k_get_reg(NULL, M68K_REG_SR) == 0x271f);
    }
    for (int count = 0; count < 20; ++count) {
        m68k_set_reg(M68K_REG_PC, pc);
        m68k_set_reg(M68K_REG_D0, 0x12340000 + count);
        assert(m68k_execute(count * 6 + 10) == count * 6 + 10);
        assert(m68k_get_reg(NULL, M68K_REG_D0) == 0x1234ffff);
        assert(m68k_get_reg(NULL, M68K_REG_PC) == pc + 4);
    }
    puts("mac: DBRA slice boundaries, flags and fall-through passed");
}

static void cpu_moves(void)
{
    const unsigned pc = ROM_ADDR + 0x300, sp = RAM_HIGH_ADDR + 0x8000;
    static const uint16_t program[] = {
        0x7080,                 /* moveq #-128,d0 */
        0x307c, 0x8001,         /* movea.w #$8001,a0 */
        0x2f00,                 /* move.l d0,-(sp) */
        0x121f,                 /* move.b (sp)+,d1 */
        0x6710,                 /* beq.s (not taken) */
        0x6100, 0x0006,         /* bsr.w pc+20 */
        0x6004, 0x4e71,         /* bra.s pc+22, nop */
        0x4e75,                 /* rts */
        0x48e7, 0xc080,         /* movem.l d0-d1/a0,-(sp) */
        0x4cdf, 0x0103          /* movem.l (sp)+,d0-d1/a0 */
    };
    for (unsigned i = 0; i < sizeof program / sizeof program[0]; ++i)
        WRITE_WORD(rom, 0x300 + 2 * i, program[i]);
    m68k_set_reg(M68K_REG_SR, 0x2717);
    m68k_set_reg(M68K_REG_SP, sp);
    m68k_set_reg(M68K_REG_PC, pc);
    m68k_set_reg(M68K_REG_D1, 0x12345600);
    m68k_execute(1);
    assert(m68k_get_reg(NULL, M68K_REG_D0) == 0xffffff80u);
    assert(m68k_get_reg(NULL, M68K_REG_SR) == 0x2718);
    m68k_execute(1);
    assert(m68k_get_reg(NULL, M68K_REG_A0) == 0xffff8001u);
    assert(m68k_get_reg(NULL, M68K_REG_SR) == 0x2718);
    m68k_execute(1);
    assert(cpu_read_long(sp - 4) == 0xffffff80u);
    m68k_execute(1);
    assert(m68k_get_reg(NULL, M68K_REG_D1) == 0x123456ff);
    assert(m68k_get_reg(NULL, M68K_REG_SP) == sp - 2);
    m68k_execute(1);
    assert(m68k_get_reg(NULL, M68K_REG_PC) == pc + 12);
    m68k_execute(1);
    assert(m68k_get_reg(NULL, M68K_REG_PC) == pc + 20);
    assert(cpu_read_long(sp - 6) == pc + 16);
    m68k_execute(1);
    assert(m68k_get_reg(NULL, M68K_REG_PC) == pc + 16);
    m68k_execute(1);
    assert(m68k_get_reg(NULL, M68K_REG_PC) == pc + 22);
    m68k_execute(1);
    assert(m68k_get_reg(NULL, M68K_REG_SP) == sp - 14);
    assert(cpu_read_long(sp - 14) == 0xffffff80u);
    assert(cpu_read_long(sp - 10) == 0x123456ff);
    assert(cpu_read_long(sp - 6) == 0xffff8001u);
    m68k_set_reg(M68K_REG_D0, 0);
    m68k_set_reg(M68K_REG_D1, 0);
    m68k_set_reg(M68K_REG_A0, 0);
    m68k_execute(1);
    assert(m68k_get_reg(NULL, M68K_REG_D0) == 0xffffff80u);
    assert(m68k_get_reg(NULL, M68K_REG_D1) == 0x123456ff);
    assert(m68k_get_reg(NULL, M68K_REG_A0) == 0xffff8001u);
    assert(m68k_get_reg(NULL, M68K_REG_SP) == sp - 2);
    puts("mac: moves, stack addressing, branches and register lists passed");
}

/* Exercise native spans on synthetic data. Only the leading instruction
 * is present at each test entry. Normal launches require a matching ROM. */
static void native_services(void)
{
    via_write(1 << 9, 0);
    m68k_set_reg(M68K_REG_SR, 0x2700);
    mac_plus_dispatch = mac_plus_resources = mac_plus_ramtest = 1;

    WRITE_WORD(rom, 0x13f24, 0xb692);
    WRITE_LONG(ram, 0x5000, 0);
    WRITE_LONG(ram, 0x5008, 0x54455354);
    for (int pass = 0; pass < 2; pass++) {
        m68k_set_reg(M68K_REG_PC, ROM_ADDR + 0x13f24);
        m68k_set_reg(M68K_REG_D0, 8);
        m68k_set_reg(M68K_REG_A2, 0x5000);
        m68k_set_reg(M68K_REG_D3, 0x54455354);
        m68k_set_reg(M68K_REG_D5, 0x12340001);
        assert(m68k_execute(17) == 22);
        assert(m68k_get_reg(NULL, M68K_REG_PC) == ROM_ADDR + 0x13f24);
        assert(m68k_get_reg(NULL, M68K_REG_D5) == 0x12340000);
        assert(m68k_execute(17) == (pass ? 26 : 24));
        assert(m68k_get_reg(NULL, M68K_REG_PC) == ROM_ADDR + 0x13f2c);
        assert(m68k_get_reg(NULL, M68K_REG_A2) == 0x5010);
        assert(m68k_get_reg(NULL, M68K_REG_D5) == (pass ? 0x1234ffff : 0x12340000));
        assert((m68k_get_reg(NULL, M68K_REG_SR) & 4) == (pass ? 0 : 4));
        WRITE_LONG(ram, 0x5008, 0);
    }

    WRITE_WORD(rom, 0x1f54, 0x48e7);
    WRITE_WORD(rom, 0x1f6e, 0x45f8);
    WRITE_WORD(ram, 0x6000, 0xa873);
    for (unsigned target = 0x7000; target <= 0x7100; target += 0x100) {
        WRITE_LONG(ram, 0xc00 + 4 * 0x73, target);
        WRITE_LONG(ram, 0x8010, 0x6000);
        m68k_set_reg(M68K_REG_PC, ROM_ADDR + 0x1f54);
        m68k_set_reg(M68K_REG_SP, 0x800c);
        m68k_set_reg(M68K_REG_D1, 0xabc12345);
        m68k_set_reg(M68K_REG_D2, 0x4567);
        m68k_set_reg(M68K_REG_A2, 0x9999);
        assert(m68k_execute(73) == 80);
        assert(m68k_get_reg(NULL, M68K_REG_SP) == 0x8000);
        assert(m68k_get_reg(NULL, M68K_REG_D2) == 0x73);
        assert(READ_LONG(ram, 0x8010) == 0x6002);
        m68k_set_reg(M68K_REG_PC, ROM_ADDR + 0x1f6e);
        assert(m68k_execute(37) == 68);
        assert(READ_LONG(ram, 0x800c) == target);
        assert(m68k_get_reg(NULL, M68K_REG_D1) == 0xabc12345);
        assert(m68k_get_reg(NULL, M68K_REG_D2) == 0x4567);
        assert(m68k_get_reg(NULL, M68K_REG_A2) == 0x9999);
        assert(m68k_get_reg(NULL, M68K_REG_SP) == 0x800c);
    }
    WRITE_WORD(rom, 0xe82, 0x48d0);
    WRITE_WORD(rom, 0xe96, 0x4cd8);
    m68k_set_reg(M68K_REG_PC, ROM_ADDR + 0xe82);
    m68k_set_reg(M68K_REG_A0, 0x5000);
    m68k_set_reg(M68K_REG_A1, 0x6000);
    assert(m68k_execute(41) == 72);
    ram[0x5007] ^= 1;
    m68k_set_reg(M68K_REG_PC, ROM_ADDR + 0xe96);
    m68k_set_reg(M68K_REG_A0, 0x5000);
    m68k_set_reg(M68K_REG_D0, 0);
    assert(m68k_execute(73) == 80);
    assert(m68k_get_reg(NULL, M68K_REG_D0) == 1);
    mac_plus_dispatch = mac_plus_resources = mac_plus_ramtest = 0;
    via_write(1 << 9, 0x10);
    puts("mac: live resource maps, patched Toolbox targets and RAM error detection passed");
}

static void quit_sound(void)
{
    enum { sp = 0x8000, slot = 0x9000, chan = 0x5000 };
    ram[0x15a] = 6;
    ram[0x27e] = 5;
    memcpy(ram + 0x910, "\004risk", 5);
    for (int i = 0; i < 4; ++i) {
        WRITE_LONG(ram, slot, 0);
        WRITE_LONG(ram, sp + 10, slot);
        assert(!mac_sound_trap(0xa807, sp));
        WRITE_LONG(ram, slot, chan);
        WRITE_LONG(ram, sp + 6, chan);
        assert(!mac_sound_trap(0xa805, sp));
        if (i == 1) assert(!mac_sound_trap(0xa801, sp));
        if (i == 2) WRITE_LONG(ram, slot, 0);
        if (i == 3) memcpy(ram + 0x910, "\006Finder", 7);
        assert(mac_sound_trap(0xa9f4, sp) == (i ? 0 : chan));
        assert(!mac_sound_trap(0xa9f4, sp));
    }
    puts("mac: quit releases only the outstanding Risk sound channel");
}

static void timers(void)
{
    via_init(NULL);
    via_write(14 << 9, 0xa0); /* enable Timer 2 IRQ */
    via_write(8 << 9, 9);
    via_write(9 << 9, 0);
    via_write(4 << 9, 19);
    via_write(5 << 9, 0);
    via_tick(57);
    assert(via_read(8 << 9) == 4 && via_read(4 << 9) == 14);
    via_tick(99);
    assert(!via_read(13 << 9));
    via_tick(100);
    assert(via_read(13 << 9) == 0xa0);
    assert(via_read(9 << 9) == 255 && via_read(8 << 9) == 255);
    assert(!via_read(13 << 9));
    via_tick(200);
    assert(via_read(13 << 9) == 0x40);
    via_read(4 << 9);
    via_tick(700000);
    assert(!via_read(13 << 9)); /* no retrigger after wrap */
    via_write(9 << 9, 0);
    via_tick(700100);
    assert(via_read(13 << 9) == 0xa0);
    via_write(13 << 9, 0x20);
    via_write(14 << 9, 0x20);
    /* A continuous Timer 1 period is latch + 2, even at maximum. */
    for (unsigned latch = 0xfffe; latch <= 0xffff; ++latch) {
        via_init(NULL);
        via_write(11 << 9, 0x40);
        via_write(4 << 9, latch & 255);
        via_write(5 << 9, latch >> 8);
        unsigned first = (latch + 1) * 10;
        unsigned next = first + (latch + 2) * 10;
        via_tick(first);
        assert(via_read(13 << 9) == 0x40);
        via_write(13 << 9, 0x40);
        assert(via_deadline == next);
        via_tick(first + 10);
        assert(!via_read(13 << 9));
        via_tick(next - 10);
        assert(!via_read(13 << 9));
        via_tick(next);
        assert(via_read(13 << 9) == 0x40);
    }
    via_init(NULL);
    puts("mac: Time Manager countdown, interrupt, acknowledgement and reload passed");
}

static void audio(void)
{
    int16_t pcm[2 * SOUND_FRAMES];
    uint8_t *main_page = ram + RAM_SIZE - 0x300;
    uint8_t *alt_page = ram + RAM_SIZE - 0x5f00;
    for (int i = 0; i < SOUND_FRAMES; i++) {
        main_page[2 * i] = i & 255;
        main_page[2 * i + 1] = 0xaa;
        alt_page[2 * i] = 255 - (i & 255);
    }
    via_write(3 << 9, 0x7f);
    via_write(2 << 9, 0x80);
    via_write(1 << 9, 0x1f); /* main page, full volume */
    assert(render_sound(pcm));
    for (int i = 0; i < SOUND_FRAMES; i++) {
        assert(pcm[2 * i] == ((i & 255) - 128) * 256);
        assert(pcm[2 * i] == pcm[2 * i + 1]);
    }
    via_write(15 << 9, 0x17); /* alternate page */
    assert(render_sound(pcm) && pcm[0] == 32512 && pcm[510] == -32768);
    via_write(1 << 9, 0x11);
    assert(render_sound(pcm) && pcm[0] > 0 && pcm[0] < 32512);
    via_write(1 << 9, 0x18);
    assert(!render_sound(pcm));
    via_write(1 << 9, 0x1f);
    via_write(0, 0x80);
    assert(!render_sound(pcm));
    for (int i = 0; i < 2 * SOUND_FRAMES; i++)
        assert(!pcm[i]);

    /* A constant amplitude and 352 VIA clocks per half-cycle. There
     * are 37 toggles per buffer, so the second starts inverted. */
    memset(main_page, 64, SOUND_FRAMES * 2);
    via_write(11 << 9, 0xc0);
    via_write(4 << 9, 350 & 255);
    via_write(5 << 9, 350 >> 8);
    for (int j = 0; j < 2; j++) {
        assert(render_sound(pcm));
        for (int i = 0; i < SOUND_FRAMES; i++)
            assert(pcm[2 * i] == (((i / 10 + j) & 1) ? -8192 : 8192));
    }
    via_write(6 << 9, 174);
    via_write(7 << 9, 0);
    assert(render_sound(pcm) && pcm[18] > 0 && pcm[20] < 0 && pcm[30] > 0);
    via_write(11 << 9, 0x80); /* one-shot */
    via_write(5 << 9, 0);
    assert(render_sound(pcm) && pcm[8] > 0 && pcm[10] == 0);
    assert(!render_sound(pcm));
    puts("mac: both sound pages, stereo PCM, mute, volume and VIA tones passed");

    via_write(11 << 9, 0);
    via_write(0, 0);
    memset(main_page, 128, SOUND_FRAMES * 2);
    main_page[100] = 48;
    capture_brief_sound();
    main_page[100] = 128;
    main_page[102] = 216;
    capture_brief_sound();
    main_page[102] = 128;
    assert(finish_sound(pcm));
    assert(pcm[100] == -20480 && pcm[103] == 22528);
    assert(!finish_sound(pcm));
    puts("mac: sub-frame samples survive buffer clearing and play once");
    memset(main_page, 64, SOUND_FRAMES * 2);
    busy = 1;
    play_sound();
    assert(sound_failed && sound < 0 && !starts && !writes);
    close_sound();
    busy = 0;
    play_sound();
    assert(starts == 1 && writes == 1 && last_write.frames == 740);
#if UINTPTR_MAX == UINT32_MAX
    const int16_t *out = (const int16_t *)(uintptr_t)last_write.data_ptr;
    for (int i = 0; i < 740; i++)
        assert(!out[i] && out[740 + i] == -16384);
#endif
    play_sound();
    assert(starts == 1 && writes == 2 && last_write.frames == 370);
    via_write(0, 0x80);
    for (int i = 0; i < 10; i++)
        play_sound();
    assert(writes == 5);
    close_sound();
    puts("mac: stream startup, idle, busy device and console release passed");
}

int main(void)
{
    /* Exercise the Plus v3 display patch on a blank ROM with the version tag. */
    WRITE_LONG(rom, 0, 0x4d1f8172);
    assert(!rom_patch(rom));
    assert(READ_WORD(rom, 0x50) == 0xa801 && READ_WORD(rom, 0x54) == 0xa9f4);
    assert(READ_WORD(rom, 0x474) == 80);
    assert(READ_WORD(rom, 0x494) == 480 && READ_WORD(rom, 0x498) == 640);
    assert(READ_WORD(rom, 0x4a) == RAM_SIZE - umac_get_fb_offset());
    memset(rom, 0, sizeof rom);
    pattern_rom();
    assert(!umac_init(ram, rom, drives));
    for (int i = 0; i < 45; ++i)
        assert(!umac_loop());

    uint8_t *pattern = malloc(38400);
    assert(pattern);
    memcpy(pattern, ram + umac_get_fb_offset(), 38400);
    video(1);
    memcpy(ram + umac_get_fb_offset(), pattern, 38400);
    free(pattern);
    video(2);
    timer_dispatch();
    cpu_memory();
    code_cache();
    cpu_delay();
    cpu_moves();
    native_services();
    timers();
    sound_settings();
    audio();
    quit_sound();
}
