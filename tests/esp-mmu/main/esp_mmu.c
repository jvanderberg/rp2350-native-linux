/*
 * esp-mmu: can the ESP32's external-memory MMU give each process its own
 * PSRAM at fixed addresses, the way QMI ATRANS does on the RP2350?
 *
 * The questions are the ones docs/qmi-atrans.md answers for the RP2350:
 * does a remapped window reach the new page, is the cache tagged by virtual
 * address, which translation a write-back uses, what an unmapped access
 * does, and what a switch costs. Each result line starts with "RESULT".
 *
 * The test pages are the top pages of PSRAM. Each has a fixed alias mapping
 * that stands in for an untranslated alias (neither chip has one), and one
 * window page has its MMU entry re-pointed by the tests.
 */
#include <inttypes.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>

#include "sdkconfig.h"
#include "esp_attr.h"
#include "esp_cpu.h"
#include "esp_err.h"
#include "esp_intr_alloc.h"
#include "esp_psram.h"
#include "esp_rom_sys.h"
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "hal/mmu_ll.h"
#include "soc/interrupts.h"
#include "soc/soc.h"

#if CONFIG_IDF_TARGET_ESP32S3
#include "esp32s3/rom/cache.h"
#include "esp_mmu_map.h"
#include "hal/cache_ll.h"
#include "soc/ext_mem_defs.h"
#include "soc/extmem_reg.h"
#define CHIP "ESP32-S3"
#define PAGE_SHIFT 16
#define HAVE_EXEC 1
#elif CONFIG_IDF_TARGET_ESP32
#include "esp32/rom/cache.h"
#include "soc/dport_access.h"
#include "soc/dport_reg.h"
#define CHIP "ESP32"
#define PAGE_SHIFT 15
#define HAVE_EXEC 0
#else
#error "esp-mmu supports the ESP32 and the ESP32-S3"
#endif

#define PAGE (1u << PAGE_SHIFT)
#define WORDS (PAGE / 4)
#define NPHYS 8
#define MAGIC 0x5eedf00du
#define MHZ CONFIG_ESP_DEFAULT_CPU_FREQ_MHZ

static uint32_t s_phys[NPHYS];            /* physical address of each test page */
static volatile uint32_t *s_alias[NPHYS]; /* fixed mapping of each test page */
static volatile uint32_t *s_win;          /* the window the tests re-point */
static uint32_t s_win_entry;
static uint32_t s_line = 32;              /* data cache line, bytes */
#if CONFIG_IDF_TARGET_ESP32
static volatile uint32_t *s_evict;        /* 64 KiB read to evict the cache */
#endif
#if HAVE_EXEC
static uint32_t s_x;                      /* instruction-bus window */
static volatile uint32_t *s_xd;           /* the data-bus view of its entry */
static uint32_t s_x_entry;
static uint32_t s_x_phys[2];              /* pages holding code for it */
#endif

/* ---- the chip's operations ---------------------------------------------- */

static IRAM_ATTR void set_entry(uint32_t entry, uint32_t paddr)
{
    mmu_ll_write_entry(0, entry, mmu_ll_format_paddr(0, paddr, MMU_TARGET_PSRAM0),
                       MMU_TARGET_PSRAM0);
}

static IRAM_ATTR void clear_entry(uint32_t entry)
{
    mmu_ll_set_entry_invalid(0, entry);
}

/* Write every dirty data line back. The ESP32 has no operation for it:
 * reading 64 KiB of other PSRAM evicts the whole 32 KiB cache, as
 * esp_psram_extram_writeback_cache() does. */
static IRAM_ATTR void wb_all(void)
{
#if CONFIG_IDF_TARGET_ESP32S3
    Cache_WriteBack_All();
#else
    uint32_t sink = 0;
    for (uint32_t i = 0; i < 2 * 32768 / 4; i += 8) {
        sink += s_evict[i];
    }
    __asm__ volatile("" ::"r"(sink));
#endif
}

/* Drop every data line, dirty or not. */
static IRAM_ATTR void inv_all(void)
{
#if CONFIG_IDF_TARGET_ESP32S3
    Cache_Invalidate_DCache_All();
#else
    /* Nothing may run from flash while the cache is off. */
    UBaseType_t s = portSET_INTERRUPT_MASK_FROM_ISR();
    Cache_Read_Disable(0);
    Cache_Flush(0);
    Cache_Read_Enable(0);
    portCLEAR_INTERRUPT_MASK_FROM_ISR(s);
#endif
}

/* By address where the chip has it; otherwise the whole cache. */
static IRAM_ATTR void wb_range(volatile void *p, uint32_t n)
{
#if CONFIG_IDF_TARGET_ESP32S3
    Cache_WriteBack_Addr((uint32_t)p, n);
#else
    (void)p, (void)n;
    wb_all();
#endif
}

static IRAM_ATTR void inv_range(volatile void *p, uint32_t n)
{
#if CONFIG_IDF_TARGET_ESP32S3
    Cache_Invalidate_Addr((uint32_t)p, n);
#else
    (void)p, (void)n;
    inv_all();
#endif
}

/* ---- patterns ------------------------------------------------------------ */

/* Every word names its page and its offset, so a read says where it came from. */
static inline uint32_t pat(int page, uint32_t word)
{
    return 0xa5000000u | ((uint32_t)page << 16) | word;
}

static const char *who(uint32_t v)
{
    static char bufs[4][24];
    static unsigned n;
    char *buf = bufs[n++ % 4];
    if (v == MAGIC) {
        return "MAGIC";
    }
    if ((v & 0xff000000u) == 0xa5000000u) {
        snprintf(buf, sizeof bufs[0], "P%" PRIu32 "[%" PRIu32 "]", (v >> 16) & 0xff, v & 0xffff);
        return buf;
    }
    snprintf(buf, sizeof bufs[0], "0x%08" PRIx32, v);
    return buf;
}

static IRAM_ATTR void fill(volatile uint32_t *p, int page)
{
    for (uint32_t i = 0; i < WORDS; i++) {
        p[i] = pat(page, i);
    }
}

static IRAM_ATTR uint32_t mismatches(volatile uint32_t *p, int page)
{
    uint32_t bad = 0;
    for (uint32_t i = 0; i < WORDS; i++) {
        bad += p[i] != pat(page, i);
    }
    return bad;
}

/* Put every test page back to its pattern, written back, nothing cached. */
static void reset_pages(void)
{
    for (int i = 0; i < NPHYS; i++) {
        fill(s_alias[i], i);
    }
    wb_all();
    inv_all();
    set_entry(s_win_entry, s_phys[0]);
    inv_all();
}

/* Read one test page's word as the device holds it. */
static uint32_t device_word(int page, uint32_t word)
{
    inv_range(&s_alias[page][word], 4);
    return s_alias[page][word];
}

#define CRIT_BEGIN() UBaseType_t _crit = portSET_INTERRUPT_MASK_FROM_ISR()
#define CRIT_END() portCLEAR_INTERRUPT_MASK_FROM_ISR(_crit)

static void result(const char *name, const char *fmt, ...) __attribute__((format(printf, 2, 3)));
static void result(const char *name, const char *fmt, ...)
{
    va_list ap;
    printf("RESULT %-22s ", name);
    va_start(ap, fmt);
    vprintf(fmt, ap);
    va_end(ap);
    printf("\n");
}

/* ---- setup --------------------------------------------------------------- */

static void setup(void)
{
    size_t psram = esp_psram_get_size();
#if CONFIG_IDF_TARGET_ESP32S3
    s_line = Cache_Get_DCache_Line_Size();
    struct cache_mode im = {.icache = 1}, dm = {.icache = 0};
    Cache_Get_Mode(&im);
    Cache_Get_Mode(&dm);
    printf("caches: I %" PRIu32 " KiB %u-way %u B lines, D %" PRIu32 " KiB %u-way %u B lines\n",
           im.cache_size / 1024, im.cache_ways, im.cache_line_size,
           dm.cache_size / 1024, dm.cache_ways, dm.cache_line_size);

    /* Top pages of PSRAM: NPHYS test pages, one for the window's first
     * mapping, two for code. Each esp_mmu_map call takes pages no other
     * call took, so none of them is refused as already mapped. */
    uint32_t top = (psram & ~(PAGE - 1)) - (NPHYS + 3) * PAGE;
    for (int i = 0; i < NPHYS; i++) {
        s_phys[i] = top + i * PAGE;
    }
    const int rw = MMU_MEM_CAP_READ | MMU_MEM_CAP_WRITE | MMU_MEM_CAP_8BIT | MMU_MEM_CAP_32BIT;
    void *p;
    ESP_ERROR_CHECK(esp_mmu_map(s_phys[0], NPHYS * PAGE, MMU_TARGET_PSRAM0, rw,
                                ESP_MMU_MMAP_FLAG_PADDR_SHARED, &p));
    for (int i = 0; i < NPHYS; i++) {
        s_alias[i] = (volatile uint32_t *)((uint8_t *)p + i * PAGE);
    }
    ESP_ERROR_CHECK(esp_mmu_map(top + NPHYS * PAGE, PAGE, MMU_TARGET_PSRAM0, rw,
                                ESP_MMU_MMAP_FLAG_PADDR_SHARED, &p));
    s_win = p;
    s_win_entry = mmu_ll_get_entry_id(0, (uint32_t)p);

    s_x_phys[0] = top + (NPHYS + 1) * PAGE;
    s_x_phys[1] = top + (NPHYS + 2) * PAGE;
    ESP_ERROR_CHECK(esp_mmu_map(s_x_phys[0], PAGE, MMU_TARGET_PSRAM0, MMU_MEM_CAP_EXEC,
                                ESP_MMU_MMAP_FLAG_PADDR_SHARED, &p));
    s_x = (uint32_t)p;
    s_x_entry = mmu_ll_get_entry_id(0, s_x);
    s_xd = (volatile uint32_t *)(SOC_MMU_DBUS_VADDR_BASE + (s_x & SOC_MMU_VADDR_MASK));
    printf("window %p (entry %" PRIu32 "), exec window 0x%08" PRIx32 " = data 0x%08" PRIx32
           " (entry %" PRIu32 ")\n", s_win, s_win_entry, s_x, (uint32_t)s_xd, s_x_entry);
#else
    /* The PSRAM driver maps the 4 MiB window one to one. Use its top 8
     * pages as the aliases, its last page as the window, and its first
     * 64 KiB to evict the cache. Nothing else uses PSRAM (USE_MEMMAP). */
    uint32_t mapped = psram < 4 * 1024 * 1024 ? psram : 4 * 1024 * 1024;
    uint32_t npages = mapped / PAGE;
    for (int i = 0; i < NPHYS; i++) {
        uint32_t v = SOC_EXTRAM_DATA_LOW + (npages - 1 - NPHYS + i) * PAGE;
        s_alias[i] = (volatile uint32_t *)v;
        uint32_t e = mmu_ll_get_entry_id(0, v);
        s_phys[i] = (mmu_ll_read_entry(0, e) & 0xff) << PAGE_SHIFT;
    }
    s_win = (volatile uint32_t *)(SOC_EXTRAM_DATA_LOW + (npages - 1) * PAGE);
    s_win_entry = mmu_ll_get_entry_id(0, (uint32_t)s_win);
    s_evict = (volatile uint32_t *)SOC_EXTRAM_DATA_LOW;
    printf("cache: 32 KiB per core, shared by flash and PSRAM, 32 B lines\n");
    printf("window %p (entry %" PRIu32 ")\n", s_win, s_win_entry);
#endif
    printf("PSRAM %u KiB, %u KiB pages, test pages at physical 0x%06" PRIx32 "..0x%06" PRIx32 "\n",
           (unsigned)(psram / 1024), PAGE / 1024, s_phys[0], s_phys[NPHYS - 1] + PAGE - 1);
    reset_pages();
}

/* ---- behaviour ----------------------------------------------------------- */

static void test_remap(void)
{
    uint32_t bad[2];
    for (int i = 0; i < 2; i++) {
        set_entry(s_win_entry, s_phys[i]);
        inv_all();
        bad[i] = mismatches(s_win, i);
    }
    result("remap", "%s (window as P0: %" PRIu32 " bad words, as P1: %" PRIu32 ")",
           bad[0] == 0 && bad[1] == 0 ? "PASS" : "FAIL", bad[0], bad[1]);
    reset_pages();
}

/* After a remap with no maintenance, does a cached line still answer? */
static void test_tags(void)
{
    set_entry(s_win_entry, s_phys[0]);
    inv_all();
    (void)s_win[0];                       /* cache P0's first line */
    set_entry(s_win_entry, s_phys[1]);    /* no maintenance */
    uint32_t cached = s_win[0];
    uint32_t fresh = s_win[WORDS / 2];    /* a line that wasn't cached */
    result("tag-after-remap", "cached line reads %s, uncached line reads %s: %s", who(cached),
           who(fresh), (cached >> 16 & 0xff) == 0 ? "virtually tagged (flush on switch)"
                                                  : "follows the remap");
    reset_pages();
}

/* A line dirtied under P0, written back after the window moved to P1:
 * where does it land? (On the RP2350 it lands in P1.) */
static void writeback_case(const char *name, int how)
{
    set_entry(s_win_entry, s_phys[0]);
    inv_all();
    s_win[0] = MAGIC;                     /* dirty, write-allocated */
    set_entry(s_win_entry, s_phys[1]);    /* no maintenance */
    switch (how) {
    case 0: wb_range(s_win, s_line); break;
    case 1: wb_all(); break;
    case 2: {                             /* evict it by reading other pages */
        uint32_t sink = 0;
        for (int pg = 2; pg < NPHYS; pg++) {
            for (uint32_t i = 0; i < WORDS; i += s_line / 4) {
                sink += s_alias[pg][i];
            }
        }
        __asm__ volatile("" ::"r"(sink));
        break;
    }
    }
    inv_all();
    uint32_t p0 = device_word(0, 0), p1 = device_word(1, 0), p1w1 = device_word(1, 1);
    const char *verdict = p1 == MAGIC ? "landed in P1: translated at write-back (as RP2350)"
                        : p0 == MAGIC ? "landed in P0: translated when written"
                                      : "lost";
    result(name, "P0[0]=%s P1[0]=%s, P1[1]=%s: %s", who(p0), who(p1), who(p1w1), verdict);
    reset_pages();
}

static void test_writeback(void)
{
#if CONFIG_IDF_TARGET_ESP32S3
    writeback_case("writeback-by-addr", 0);
    writeback_case("writeback-all", 1);
#else
    writeback_case("writeback-evict-64k", 1);
#endif
    writeback_case("writeback-evict-sweep", 2);
}

#if CONFIG_IDF_TARGET_ESP32S3
/* On the S3 "clean" drops the dirty bit without writing back (on ARM it
 * writes back). A kernel must never use it for a switch. */
static void test_clean(void)
{
    set_entry(s_win_entry, s_phys[0]);
    inv_all();
    s_win[0] = MAGIC;
    Cache_Clean_Addr((uint32_t)s_win, s_line);
    inv_all();
    uint32_t v = device_word(0, 0);
    result("clean-addr", "P0[0]=%s: %s", who(v),
           v == MAGIC ? "writes back" : "drops the write");
    reset_pages();
}
#endif

/* Two virtual pages on one physical page: does a write through one show
 * through the other? (A kernel reaching a process's page through its own
 * mapping does this.) */
static void test_synonym(void)
{
    set_entry(s_win_entry, s_phys[0]);
    inv_all();
    (void)s_alias[0][0];                  /* the alias caches the line */
    s_win[0] = MAGIC;
    wb_range(s_win, s_line);
    uint32_t stale = s_alias[0][0];
    inv_range(s_alias[0], s_line);
    uint32_t after = s_alias[0][0];
    result("synonym", "alias reads %s before invalidating it, %s after: %s", who(stale),
           who(after), stale == MAGIC ? "coherent" : "incoherent (invalidate the alias)");
    reset_pages();
}

#if HAVE_EXEC
/* entry a1, 32; movi a2, n; retw.n */
static void put_code(volatile uint32_t *p, uint32_t n)
{
    p[0] = 0x22004136u;
    p[1] = 0xf01d0000u | (n & 0xff) << 8 | 0xa0u | (n >> 8 & 0xf);
}

typedef int (*fn_t)(void);

static IRAM_ATTR int call_x(void)
{
    return ((fn_t)s_x)();
}

/* Code written through the data bus and run through the instruction bus:
 * what maintenance does it need? */
static void test_exec(void)
{
    set_entry(s_x_entry, s_x_phys[0]);
    inv_all();
    Cache_Invalidate_ICache_All();

    put_code(s_xd, 0x123);
    wb_range(s_xd, s_line);
    Cache_Invalidate_ICache_All();
    int r1 = call_x();

    put_code(s_xd, 0x124);
    wb_range(s_xd, s_line);
    int r2 = call_x();                    /* no I invalidate */
    Cache_Invalidate_ICache_All();
    int r3 = call_x();

    put_code(s_xd, 0x125);                /* not written back */
    Cache_Invalidate_ICache_All();
    int r4 = call_x();
    wb_range(s_xd, s_line);
    Cache_Invalidate_ICache_All();
    int r5 = call_x();

    /* The other code page holds 0x126; move the entry with no I invalidate. */
    set_entry(s_x_entry, s_x_phys[1]);
    inv_all();
    put_code(s_xd, 0x126);                /* through the same entry, now page 1 */
    wb_range(s_xd, s_line);
    set_entry(s_x_entry, s_x_phys[0]);
    inv_all();
    Cache_Invalidate_ICache_All();
    (void)call_x();                       /* I cache holds page 0's 0x125 */
    set_entry(s_x_entry, s_x_phys[1]);
    int r6 = call_x();
    Cache_Invalidate_ICache_All();
    int r7 = call_x();

    result("exec-written-code", "0x%x (want 0x123)", r1);
    result("exec-no-i-invalidate", "0x%x: %s", r2, r2 == 0x123 ? "stale, needs I invalidate" : "fresh");
    result("exec-i-invalidate", "0x%x (want 0x124)", r3);
    result("exec-no-d-writeback", "0x%x: %s", r4,
           r4 == 0x124 ? "I fetch misses the D cache, needs write-back" : "sees the D cache");
    result("exec-after-writeback", "0x%x (want 0x125)", r5);
    result("exec-remap-no-inv", "0x%x: %s", r6, r6 == 0x125 ? "stale, I cache virtually tagged" : "follows the remap");
    result("exec-remap-inv", "0x%x (want 0x126)", r7);
    inv_all();
    Cache_Invalidate_ICache_All();
}
#endif

/* ---- costs --------------------------------------------------------------- */

static IRAM_ATTR void dirty(uint32_t bytes)
{
    for (uint32_t off = 0; off < bytes; off += 4) {
        uint32_t page = off / PAGE, word = off % PAGE / 4;
        s_alias[page][word] = word;
    }
}

static IRAM_ATTR uint32_t sweep(uint32_t bytes, uint32_t stride)
{
    uint32_t sink = 0;
    for (uint32_t off = 0; off < bytes; off += stride) {
        sink += s_alias[off / PAGE][off % PAGE / 4];
    }
    return sink;
}

static void us(const char *name, uint32_t cycles, const char *note)
{
    result(name, "%7.1f us%s%s", cycles / (double)MHZ, note ? "  " : "", note ? note : "");
}

static void mbps(const char *name, uint32_t bytes, uint32_t cycles)
{
    result(name, "%6.1f MB/s", bytes / (cycles / (double)MHZ));
}

#define TIMED(...) ({ uint32_t _t0 = esp_cpu_get_cycle_count(); __VA_ARGS__; esp_cpu_get_cycle_count() - _t0; })

static void test_costs(void)
{
    const uint32_t total = NPHYS * PAGE;  /* 512 KiB on the S3, 256 KiB on the ESP32 */
    uint32_t c;
    char note[48];

    {
        CRIT_BEGIN();
        c = TIMED(for (int i = 0; i < 100; i++) set_entry(s_win_entry, s_phys[i & 1]));
        CRIT_END();
        result("mmu-entry-write", "%5.0f ns each", c / (double)MHZ * 10);
    }
    {
        CRIT_BEGIN();
        wb_all();
        c = TIMED(inv_all());
        CRIT_END();
        us("invalidate-all-d", c, NULL);
    }
#if CONFIG_IDF_TARGET_ESP32S3
    {
        CRIT_BEGIN();
        c = TIMED(Cache_Invalidate_ICache_All());
        CRIT_END();
        us("invalidate-all-i", c, NULL);
    }
#endif
    static const uint32_t kib[] = {0, 8, 16, 32, 64};
    for (unsigned k = 0; k < sizeof kib / sizeof kib[0]; k++) {
        CRIT_BEGIN();
        wb_all();
        inv_all();
        dirty(kib[k] * 1024);
        c = TIMED(wb_all());
        CRIT_END();
        snprintf(note, sizeof note, "with %" PRIu32 " KiB dirty", kib[k]);
        us("writeback-all", c, note);
    }
#if CONFIG_IDF_TARGET_ESP32S3
    for (int d = 0; d < 2; d++) {
        CRIT_BEGIN();
        wb_all();
        inv_all();
        if (d) {
            dirty(64 * 1024);
        }
        c = TIMED(wb_range(s_alias[0], 64 * 1024));
        CRIT_END();
        us("writeback-addr-64k", c, d ? "all dirty" : "nothing dirty");
    }
#endif
    /* A switch: write back under the old mapping, re-point 16 entries, drop everything. */
    for (unsigned k = 0; k < sizeof kib / sizeof kib[0]; k++) {
        CRIT_BEGIN();
        wb_all();
        inv_all();
        dirty(kib[k] * 1024);
        c = TIMED({
            wb_all();
            for (int i = 0; i < 16; i++) set_entry(s_win_entry, s_phys[i & 1]);
            inv_all();
        });
        CRIT_END();
        snprintf(note, sizeof note, "with %" PRIu32 " KiB dirty", kib[k]);
        us("switch", c, note);
    }
    for (uint32_t size = 8 * 1024; size <= 64 * 1024; size *= 8) {
        CRIT_BEGIN();
        wb_all();
        inv_all();
        c = TIMED(sweep(size, s_line));
        CRIT_END();
        snprintf(note, sizeof note, "%" PRIu32 " KiB cold, %.0f ns a line", size / 1024,
                 c / (double)MHZ * 1000 / (size / s_line));
        us("refill", c, note);
    }
    {
        CRIT_BEGIN();
        wb_all();
        inv_all();
        c = TIMED(sweep(total, 4));
        CRIT_END();
        mbps("read-sequential", total, c);
    }
    {
        CRIT_BEGIN();
        wb_all();
        inv_all();
        c = TIMED({ dirty(total); wb_all(); });
        CRIT_END();
        mbps("write-then-writeback", total, c);
    }
    {
        uint32_t half = total / 2;
        CRIT_BEGIN();
        wb_all();
        inv_all();
        c = TIMED({
            for (uint32_t off = 0; off < half; off += 4) {
                uint32_t s = off, d = off + half;
                s_alias[d / PAGE][d % PAGE / 4] = s_alias[s / PAGE][s % PAGE / 4];
            }
            wb_all();
        });
        CRIT_END();
        mbps("copy-then-writeback", half, c);
    }
    reset_pages();
}

/* ---- unmapped access ----------------------------------------------------- */

static volatile uint32_t s_count, s_seen, s_hits, s_st0, s_st1;

#if CONFIG_IDF_TARGET_ESP32S3
static IRAM_ATTR void fault_status(uint32_t *ilg, uint32_t *acs)
{
    *ilg = REG_READ(EXTMEM_CACHE_ILG_INT_ST_REG);
    *acs = REG_READ(EXTMEM_CORE0_ACS_CACHE_INT_ST_REG);
    cache_ll_l1_clear_illegal_error_intr(0, CACHE_LL_L1_ILG_EVENT_MASK);
    cache_ll_l1_clear_access_error_intr(0, CACHE_LL_L1_ACCESS_EVENT_MASK);
}
#define FAULT_SOURCE ETS_CACHE_IA_INTR_SOURCE
#else
static IRAM_ATTR void fault_status(uint32_t *dbug, uint32_t *unused)
{
    *dbug = DPORT_READ_PERI_REG(DPORT_PRO_DCACHE_DBUG3_REG);
    *unused = DPORT_READ_PERI_REG(DPORT_PRO_DCACHE_DBUG0_REG);
    DPORT_SET_PERI_REG_MASK(DPORT_PRO_CACHE_CTRL1_REG, DPORT_PRO_CACHE_MMU_IA_CLR);
    DPORT_CLEAR_PERI_REG_MASK(DPORT_PRO_CACHE_CTRL1_REG, DPORT_PRO_CACHE_MMU_IA_CLR);
}
#define FAULT_SOURCE ETS_MMU_IA_INTR_SOURCE
#endif

static IRAM_ATTR void fault_isr(void *arg)
{
    uint32_t a, b;
    s_seen = s_count;
    s_hits++;
    fault_status(&a, &b);
    s_st0 |= a;
    s_st1 |= b;
}

static void test_unmapped(void)
{
    uint32_t a, b, t, v;
    volatile uint32_t *w = s_win;

    /* 1. With the fault interrupt masked: what does a load return, and how long does it take? */
#if CONFIG_IDF_TARGET_ESP32S3
    esp_cpu_intr_disable(1u << ETS_CACHEERR_INUM);
#endif
    fault_status(&a, &b);
    clear_entry(s_win_entry);
    inv_all();
    t = TIMED(v = w[0]);
    fault_status(&a, &b);
#if CONFIG_IDF_TARGET_ESP32S3
    uint32_t fva = REG_READ(EXTMEM_CACHE_MMU_FAULT_VADDR_REG);
    uint32_t fct = REG_READ(EXTMEM_CACHE_MMU_FAULT_CONTENT_REG);
    result("unmapped-load", "returned %s in %" PRIu32 " cycles; ILG_ST 0x%" PRIx32 " ACS_ST 0x%" PRIx32
           " fault vaddr 0x%08" PRIx32 " content 0x%" PRIx32, who(v), t, a, b, fva, fct);
#else
    result("unmapped-load", "returned %s in %" PRIu32 " cycles; DBUG3 0x%" PRIx32 " DBUG0 0x%" PRIx32,
           who(v), t, a, b);
#endif
    /* Did the failed fill leave a line behind? Map P0 back with no maintenance. */
    set_entry(s_win_entry, s_phys[0]);
    v = w[0];
    result("unmapped-load-leftover", "after remapping to P0 without invalidating: %s", who(v));

    /* 2. A store to the unmapped page; then map P0 and write back. */
    clear_entry(s_win_entry);
    inv_all();
    t = TIMED(w[0] = MAGIC);
    fault_status(&a, &b);
    set_entry(s_win_entry, s_phys[0]);
    wb_all();
    inv_all();
    v = device_word(0, 0);
    result("unmapped-store", "took %" PRIu32 " cycles, status 0x%" PRIx32 "/0x%" PRIx32
           "; P0[0] after remap and write-back: %s", t, a, b, who(v));
#if CONFIG_IDF_TARGET_ESP32S3
    esp_cpu_intr_enable(1u << ETS_CACHEERR_INUM);
#endif
    reset_pages();

    /* 3. With the fault routed to a level-1 handler: is it taken at all,
     * and how many instructions run after the bad load before it is? */
    intr_handle_t h;
    esp_err_t err = esp_intr_alloc(FAULT_SOURCE, ESP_INTR_FLAG_LEVEL1 | ESP_INTR_FLAG_IRAM,
                                   fault_isr, NULL, &h);
    if (err != ESP_OK) {
        result("unmapped-interrupt", "esp_intr_alloc failed: %s", esp_err_to_name(err));
        return;
    }
#if CONFIG_IDF_TARGET_ESP32S3
    /* The S3 reports some bad accesses as access errors, on a second source. */
    intr_handle_t h2;
    err = esp_intr_alloc(ETS_CACHE_CORE0_ACS_INTR_SOURCE, ESP_INTR_FLAG_LEVEL1 | ESP_INTR_FLAG_IRAM,
                         fault_isr, NULL, &h2);
    if (err != ESP_OK) {
        esp_intr_free(h);
        esp_rom_route_intr_matrix(0, ETS_CACHE_IA_INTR_SOURCE, ETS_CACHEERR_INUM);
        result("unmapped-interrupt", "esp_intr_alloc (access errors) failed: %s", esp_err_to_name(err));
        return;
    }
#endif
#if CONFIG_IDF_TARGET_ESP32
    DPORT_WRITE_PERI_REG(DPORT_MMU_IA_INT_EN_REG, DPORT_MMU_IA_INT_EN);
#endif
    s_count = 0;
    s_hits = 0;
    s_seen = UINT32_MAX;
    s_st0 = s_st1 = 0;
    clear_entry(s_win_entry);
    inv_all();
    v = w[0];
    for (int i = 0; i < 1000; i++) {
        s_count++;
    }
    vTaskDelay(1);
#if CONFIG_IDF_TARGET_ESP32
    DPORT_WRITE_PERI_REG(DPORT_MMU_IA_INT_EN_REG, 0);
#endif
    esp_intr_free(h);
#if CONFIG_IDF_TARGET_ESP32S3
    esp_intr_free(h2);
    esp_rom_route_intr_matrix(0, ETS_CACHE_IA_INTR_SOURCE, ETS_CACHEERR_INUM);
    esp_rom_route_intr_matrix(0, ETS_CACHE_CORE0_ACS_INTR_SOURCE, ETS_CACHEERR_INUM);
#endif
    if (s_hits == 0) {
        result("unmapped-interrupt", "never taken (load returned %s)", who(v));
    } else {
        result("unmapped-interrupt", "taken %" PRIu32 "x, after %" PRIu32
               " loop iterations; status 0x%" PRIx32 "/0x%" PRIx32, s_hits, s_seen, s_st0, s_st1);
    }
    set_entry(s_win_entry, s_phys[0]);
    reset_pages();
}

#if HAVE_EXEC
/* Run code from an unmapped instruction page. Expected to end in a panic,
 * which halts the board (PANIC_PRINT_HALT); its report is the result. */
static void test_exec_unmapped(void)
{
    printf("RESULT exec-unmapped         calling 0x%08" PRIx32 " with its entry invalid...\n", s_x);
    fflush(stdout);
    vTaskDelay(pdMS_TO_TICKS(100));
    clear_entry(s_x_entry);
    Cache_Invalidate_ICache_All();
    int r = call_x();
    result("exec-unmapped", "returned 0x%x: no fault", r);
}
#endif

static void run_all(void)
{
    test_remap();
    test_tags();
    test_writeback();
#if CONFIG_IDF_TARGET_ESP32S3
    test_clean();
#endif
    test_synonym();
#if HAVE_EXEC
    test_exec();
#endif
    test_costs();
    test_unmapped();
    printf("done\n");
}

void app_main(void)
{
    printf("\nesp-mmu on %s at %d MHz\n", CHIP, MHZ);
    if (!esp_psram_is_initialized()) {
        printf("RESULT psram                  none found: nothing to test\n");
        return;
    }
    setup();
    run_all();
    printf("keys: r = run again%s\n", HAVE_EXEC ? ", x = execute from an unmapped page (halts)" : "");
    for (;;) {
        int c = getchar();
        if (c == EOF) {
            vTaskDelay(pdMS_TO_TICKS(20));
        } else if (c == 'r') {
            run_all();
#if HAVE_EXEC
        } else if (c == 'x') {
            test_exec_unmapped();
#endif
        }
    }
}
