@ offset-verbatim
/* memcpy for offset processes (docs/offset-processes.md), replacing musl's
 * arm/memcpy.S, which uses r9 as a general register.
 * The pointers arrive as offsets: r1 and r3 (the destination; r0 stays the
 * offset it returns) are made absolute once, and the window .offset_abs
 * lists tells the kernel to rebase them if it moves the process while
 * they are. Unaligned ldr/str are fine on the M33; ldm/stm/strd are only
 * used aligned. */
	.syntax unified
	.thumb
	.text
	.global memcpy
	.type memcpy,%function
	.p2align 2
	.thumb_func
memcpy:
	add	r1, r9
.Lw_s:
	add.w	r3, r0, r9
	cmp	r2, #16
	bhs	.Lbig
.Ltail:					@ the low 4 bits of r2
	lsls	r2, r2, #29		@ C = 8, N = 4
	itttt	cs
	ldrcs	r12, [r1], #4
	strcs	r12, [r3], #4
	ldrcs	r12, [r1], #4
	strcs	r12, [r3], #4
	itt	mi
	ldrmi	r12, [r1], #4
	strmi	r12, [r3], #4
	lsls	r2, r2, #2		@ C = 2, N = 1
	itt	cs
	ldrhcs	r12, [r1], #2
	strhcs	r12, [r3], #2
	itt	mi
	ldrbmi	r12, [r1]
	strbmi	r12, [r3]
	bx	lr

.Lbig:
	push	{r0, r4-r8, r11, lr}
	negs	r12, r3			@ align the destination
	ands	r12, r12, #3
	beq	1f
	subs	r2, r2, r12
	lsls	r12, r12, #31		@ N = 1, C = 2
	itt	mi
	ldrbmi	r4, [r1], #1
	strbmi	r4, [r3], #1
	itt	cs
	ldrhcs	r4, [r1], #2
	strhcs	r4, [r3], #2
1:	tst	r1, #3
	bne	.Lunal
	subs	r2, r2, #32
	blo	2f
3:	ldmia	r1!, {r4-r8, r11, r12, lr}
	subs	r2, r2, #32
	stmia	r3!, {r4-r8, r11, r12, lr}
	bhs	3b
2:	lsls	r12, r2, #28		@ C = 16
	itt	cs
	ldmiacs	r1!, {r4-r7}
	stmiacs	r3!, {r4-r7}
	pop	{r0, r4-r8, r11, lr}
	b	.Ltail

.Lunal:					@ source unaligned: unaligned loads
	subs	r2, r2, #32
	blo	2f
3:	ldr	r4, [r1]
	ldr	r5, [r1, #4]
	ldr	r6, [r1, #8]
	ldr	r7, [r1, #12]
	ldr	r8, [r1, #16]
	ldr	r11, [r1, #20]
	ldr	r12, [r1, #24]
	ldr	lr, [r1, #28]
	adds	r1, r1, #32
	subs	r2, r2, #32
	stmia	r3!, {r4-r8, r11, r12, lr}
	bhs	3b
2:	lsls	r12, r2, #28		@ C = 16
	bcc	4f
	ldr	r4, [r1]
	ldr	r5, [r1, #4]
	ldr	r6, [r1, #8]
	ldr	r7, [r1, #12]
	adds	r1, r1, #16
	stmia	r3!, {r4-r7}
4:	pop	{r0, r4-r8, r11, lr}
	b	.Ltail
.Lw_e:
	.size memcpy, .-memcpy
	.pushsection .offset_abs,"",%progbits
	.word	.Lw_s, .Lw_e, (1 << 1) | (1 << 3)
	.popsection
