// SPDX-License-Identifier: MIT
// Exercise FCEUmm's internal fetch pipeline without a cartridge.
#include <assert.h>
#include "ppu.c"

uint8_t *VPage[8], *MMC5BGVPage[8], *MMC5SPRVPage[8];
uint8_t mmc5ABMode;
int geniestage;
void (*InputScanlineHook)(uint8_t *, uint8_t *, uint32_t, int);

int main(void)
{
    static uint8_t pattern[1024], line[256];
    makeppulut();
    VPage[0] = pattern;
    vnapage[0] = NTARAM;
    pattern[0] = 0xff;
    PALRAM[1] = 9;
    PPU[1] = 0x0a;
    sphitx = 0x100;
    Pline = Plinef = line;

    // Fetch two tiles while their output is discarded. The next eight
    // pixels must still use the first tile's shifted pattern.
    skip_pixels = 1;
    RefreshLine(16);
    assert(firsttile == 2 && RefreshAddr == 2);
    skip_pixels = 0;
    RefreshLine(24);
    for (int i = 0; i < 8; i++)
        assert(line[i] == 9);
    return 0;
}
