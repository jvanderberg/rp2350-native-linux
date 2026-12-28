# esp-mmu

A bare-metal-style ESP-IDF test of whether an ESP32's external-memory MMU
can do what QMI ATRANS does here ([qmi-atrans.md](../../docs/qmi-atrans.md)):
give each process its own PSRAM at fixed addresses by re-pointing a window.
It builds for the classic ESP32 (the TTGO VGA32's ESP32-WROVER) and the
ESP32-S3.

    ./build.sh esp32                          # classic ESP32
    ./build.sh esp32s3                        # S3, octal PSRAM
    ./build.sh esp32s3 quad                   # S3, quad PSRAM
    PORT=/dev/cu.usbserial-XXXX ./build.sh esp32 flash monitor

It needs ESP-IDF v5.4 at `~/esp/esp-idf` (or `IDF_PATH`). The app runs one
core with PSRAM mapped but kept out of the heap, takes the top pages of
PSRAM, and prints one `RESULT` line per finding:

| Result | Question |
|---|---|
| `remap` | does a re-pointed window reach the new page? |
| `tag-after-remap` | does a cached line survive a remap (virtually tagged)? |
| `writeback-*` | a line dirtied under page A, written back after the window moved to B: where does it land? |
| `clean-addr` (S3) | does the S3's "clean" write back, or drop the write? |
| `synonym` | are two mappings of one page coherent? |
| `exec-*` (S3) | code written through the data bus, run through the instruction bus: what maintenance does it need? |
| `mmu-entry-write`, `invalidate-*`, `writeback-*`, `switch`, `refill` | what a switch costs |
| `read-sequential`, `write-then-writeback`, `copy-then-writeback` | PSRAM bandwidth through the cache |
| `unmapped-*` | what a load or store through an invalid entry returns, what it reports, and how late its interrupt comes |

After the run, `r` runs it again; on the S3, `x` executes from an unmapped
page, which is expected to panic and halt the board.

Neither chip has an untranslated alias, so each test page also has a fixed
mapping of its own, read after invalidating it, to see what the device
holds. The classic ESP32 has no write-back operation: `wb_all` reads 64 KiB
of other PSRAM to evict the cache, as ESP-IDF does.
