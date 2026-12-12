.syntax unified
.thumb
.global isr_svcall
.thumb_func
isr_svcall:
    /* First SVC is privileged startup on MSP. All later calls from
       unprivileged thread mode have a hardware frame on the PSP. */
    movs r0, #0
    tst lr, #4
    beq 1f
    mrs r0, psp
    stmdb r0!, {r4-r11}
1:  bl schedule
    ldmia r0!, {r4-r11}
    msr psp, r0
    movs r0, #3
    msr control, r0
    isb
    ldr lr, =0xfffffffd
    bx lr

.section .rodata.user,"a"
.balign 4
.macro blob name, file
.global \name, \name\()_end
\name:
.incbin "\file"
.balign 4
\name\()_end:
.endm
blob ring, ring/user.bin
blob ring_data, ring/data.bin
blob ring_fixes, ring/fixups.bin
blob mix, mix/user.bin
blob mix_data, mix/data.bin
blob mix_fixes, mix/fixups.bin

.text
.global isr_memmanage
.thumb_func
isr_memmanage:
    tst lr, #4
    beq isr_hardfault
    mrs r0, psp
    b check_guard
