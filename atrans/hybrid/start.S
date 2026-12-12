/* SPDX-License-Identifier: MIT */
.syntax unified
.thumb
.section .entry,"ax"
.global _start
.type _start,%function
_start:
    ldr r0, =__fixups
    ldr r1, =0x11010000
    sub r1, r9, r1
    ldr r2, [r0], #4
    cbz r2, 2f
1:  ldr r3, [r0], #4
    ldr ip, [r9, r3]
    add ip, r1
    str ip, [r9, r3]
    subs r2, #1
    bne 1b
2:  ldr r0, =main
    ldr r1, [sp]
    add r2, sp, #4
    movs r3, #0
    push {r3,lr}
    bl __libc_start_main
    udf #0
.section .note.GNU-stack,"",%progbits
