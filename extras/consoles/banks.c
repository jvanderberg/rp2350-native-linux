// SPDX-License-Identifier: MIT
// Host fills this read-only segment before sending snes-4m to the board.
// It occupies the ATRANS text window, leaving the data window for the
// first 3 MiB and the emulator's writable state.
const unsigned char glass_banks[0x100000] __attribute__((aligned(32))) =
    "GLASS-HIROM-BANKS-v1";
