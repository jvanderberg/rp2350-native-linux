/* Insert before .text in atrans-v3.ld for CONFIG_RP2350_GLASS_UTEXT.
 * Only code goes here. The MPU exposes this area read-only. */
.sram.text 0x20029000 : {
    /* NES */
    *src/x6502.o(.text*)
    *src/ppu.o(.text*)
    *src/sound.o(.text*)
    *src/cart.o(.text*)
    *src/fceu.o(.text*)
    *(.text.nes_frame)

    /* SNES */
    *source/cpuops.o(.text*)
    *source/getset.o(.text*)
    *source/cpuexec.o(.text*)
    *source/spc700.o(.text*)
    *source/dma.o(.text*)
    *source/ppu.o(.text.S9xSetPPU .text.S9xGetPPU .text.S9xSetCPU .text.S9xGetCPU)
    *source/soundux.o(.text.MixStereo* .text.S9xMixSamples .text.DecodeBlock*)
    *source/gfx.o(.text.shared_objects* .text.flat_mode7* .text.S9xSetupOBJ .text.DrawBackground .text.DrawOBJS .text.S9xUpdateScreen .text.RenderLine)
    *source/tile.o(.text.ConvertTile* .text.DrawTile16 .text.DrawClippedTile16)
    *source/tile.o(.text.DrawTile16Add1_2 .text.DrawClippedTile16Add1_2 .text.WRITE_4PIXELS16*ADD1_2)
    *(.text.snes_output .text.snes_rows)
}
ASSERT(. <= 0x2003d000, "SRAM code overlaps Glass")
. = 0x11C00000;
