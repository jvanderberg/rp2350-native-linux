@ offset-verbatim
/* memset for offset processes: the destination offset made absolute once
 * in r3 (r0 stays the offset returned), listed in .offset_abs. */
	.syntax unified
	.thumb
	.text
	.global memset
	.type memset,%function
	.p2align 2
	.thumb_func
memset:
	add.w	r3, r0, r9
.Lw_s:
	uxtb	r1, r1
	orr	r1, r1, r1, lsl #8
	orr	r1, r1, r1, lsl #16
	cmp	r2, #16
	blo	.Ltail
	negs	r12, r3			@ align the destination
	ands	r12, r12, #3
	beq	1f
	subs	r2, r2, r12
	lsls	r12, r12, #31		@ N = 1, C = 2
	it	mi
	strbmi	r1, [r3], #1
	it	cs
	strhcs	r1, [r3], #2
1:	mov	r12, r1
	subs	r2, r2, #16
	blo	2f
3:	strd	r1, r12, [r3], #8
	strd	r1, r12, [r3], #8
	subs	r2, r2, #16
	bhs	3b
2:	@ r2 + 16 is what's left; the low 4 bits of r2 are the same
.Ltail:
	lsls	r2, r2, #29		@ C = 8, N = 4
	itt	cs
	strcs	r1, [r3], #4
	strcs	r1, [r3], #4
	it	mi
	strmi	r1, [r3], #4
	lsls	r2, r2, #2		@ C = 2, N = 1
	it	cs
	strhcs	r1, [r3], #2
	it	mi
	strbmi	r1, [r3]
	bx	lr
.Lw_e:
	.size memset, .-memset
	.pushsection .offset_abs,"",%progbits
	.word	.Lw_s, .Lw_e, (1 << 3)
	.popsection
