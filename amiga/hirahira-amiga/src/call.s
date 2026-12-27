| HiraHira for Amiga: the program entry and the calls to the AmigaOS libraries.
|
| Assembled with GNU as for m68k (binutils-m68k-linux-gnu, in the Rust toolchain image) and
| linked with the rustc objects. Few functions, because the rest is in Rust:
|
| - _start: AmigaDOS calls the program with the arguments in a0 and their length in d0; it
|   passes them to hirahira_main like a C function, on the stack;
| - amiga_call: calls a library function with the base in a6 and the registers taken from a
|   Regs structure (d0-d7, a0-a5). Returns d0, and writes d0 and d1 into the structure.
| - hirahira_call4: the same for functions that take only d0, d1, a0 and a1, without a structure.
| - the LZ decoder of the assets, hirahira_unpack, is in unpack.s: the stub of the crunched
|   executable (stub.s) has it too.
| - hirahira_light: the colours of a step of a fade into their copper instructions, and into a
|   real list.
| - hirahira_petal: the rows of a falling petal's drawing into the chain of its sprite.
| - memcpy, memset and memcmp: they replace the weak ones of compiler_builtins, and work a long
|   at a time.
| - the bare machine's level 3 interrupt, and the vertical blank of the living colours, at the end.

	.section .text._start,"ax",@progbits
	.globl	_start
_start:
	movem.l	%d1-%d4,-(%sp)		| what the stub noted, if d1 is its mark (stub.s)
	move.l	%sp,%a1
	move.l	%a1,-(%sp)
	move.l	%d0,-(%sp)		| length of the arguments
	move.l	%a0,-(%sp)		| arguments
	jsr	hirahira_main
	lea	28(%sp),%sp
	rts

| u32 amiga_call(Regs *regs, void *base, i32 offset)
	.section .text.amiga_call,"ax",@progbits
	.globl	amiga_call
amiga_call:
	movem.l	%d2-%d7/%a2-%a6,-(%sp)	| 11 registers: 44 bytes
	move.l	48(%sp),%a0		| regs
	move.l	52(%sp),%a6		| the library base
	move.l	56(%sp),%d0		| the LVO offset, negative
	move.l	%a0,-(%sp)		| regs, to write the result into
	lea	1f(%pc),%a1
	move.l	%a1,-(%sp)		| where the function returns
	lea	0(%a6,%d0.l),%a1
	move.l	%a1,-(%sp)		| the function
	movem.l	(%a0),%d0-%d7/%a0-%a5
	rts				| jump to the function, which will return to 1:
1:	move.l	(%sp)+,%a1		| regs
	move.l	%d0,(%a1)
	move.l	%d1,4(%a1)
	movem.l	(%sp)+,%d2-%d7/%a2-%a6
	rts

| u32 hirahira_call4(void *base, i32 offset, u32 d0, u32 d1, u32 a0, u32 a1): a library function
| that takes at most d0, d1, a0 and a1, the ones a C function may clobber. Without amiga_call's
| cleared Regs structure, fourteen loaded registers and eleven saved ones: the calls of every
| loop (WaitTOF, QBlit, SetSignal, Wait, Forbid...) cost 50 µs each on the stock A1200.
	.section .text.hirahira_call4,"ax",@progbits
	.globl	hirahira_call4
hirahira_call4:
	move.l	%a6,-(%sp)
	move.l	8(%sp),%a6		| the base
	move.l	12(%sp),%d0		| the LVO offset, negative
	pea	1f(%pc)			| where the function returns
	pea	0(%a6,%d0.l)		| the function
	movem.l	24(%sp),%d0-%d1/%a0-%a1	| the arguments, after a6 and the two addresses
	rts				| jump to the function, which will return to 1:
1:	move.l	(%sp)+,%a6
	rts

| u32 hirahira_read_eclock(void *base, u32 value[2]): ReadEClock of timer.device, with a0 only.
| With amiga_call it cost a cleared Regs structure and fourteen loaded registers: almost 60 µs on
| the stock A1200, and the loop reads it a dozen times.
	.section .text.hirahira_read_eclock,"ax",@progbits
	.globl	hirahira_read_eclock
hirahira_read_eclock:
	move.l	%a6,-(%sp)
	move.l	8(%sp),%a6		| the device base
	move.l	12(%sp),%a0		| the EClockVal
	jsr	-60(%a6)
	move.l	(%sp)+,%a6
	rts

| The c2p, from chunky to planes, like planar::convert in Rust: 16 pixels, one byte each, read as
| four long words, become one word per plane. LLVM's m68k backend keeps the shift constants on
| the stack and reloads their values on every loop; here they all sit in registers: a, b, c, d
| in d0-d3, d4 as scratch, the masks in d5 and d6, the shift by 14 in d7, which the caller sets:
| lsr.l with a register counts modulo 64, so the high word of d7 is free.

| Swaps inside \x the bits of the mask \mask with those \shift places higher.
	.macro	delta x, mask, shift
	move.l	\x,%d4
	lsr.l	\shift,%d4
	eor.l	\x,%d4
	and.l	\mask,%d4
	eor.l	%d4,\x
	lsl.l	\shift,%d4
	eor.l	%d4,\x
	.endm

| Swaps the bits of the mask \mask of \low with those \shift places higher in \high.
	.macro	merge high, low, mask, shift
	move.l	\high,%d4
	lsr.l	\shift,%d4
	eor.l	\low,%d4
	and.l	\mask,%d4
	eor.l	%d4,\low
	lsl.l	\shift,%d4
	eor.l	%d4,\high
	.endm

| The 16 pixels from (a0)+ in the four long words, converted: plane k in d3 low, d1 low, d3 high,
| d1 high, d2 low, d0 low, d2 high, d0 high, for k from 0 to 7.
	.macro	convert16
	move.l	(%a0)+,%d0
	move.l	(%a0)+,%d1
	move.l	(%a0)+,%d2
	move.l	(%a0)+,%d3
	move.l	#0x0000cccc,%d5
	move.l	#0x00aa00aa,%d6
	delta	%d0, %d5, %d7
	delta	%d0, %d6, #7
	delta	%d1, %d5, %d7
	delta	%d1, %d6, #7
	delta	%d2, %d5, %d7
	delta	%d2, %d6, #7
	delta	%d3, %d5, %d7
	delta	%d3, %d6, #7
	move.l	#0x00ff00ff,%d5
	move.l	#0x0f0f0f0f,%d6
	merge	%d2, %d0, %d5, #8
	merge	%d3, %d1, %d5, #8
	merge	%d1, %d0, %d6, #4
	merge	%d3, %d2, %d6, #4
	.endm

| The 16 pixels from (a0)+ converted for 6 planes only, with fewer swaps than convert16: plane k
| in d3 low, d1 low, d3 high, d1 high, d2 low, d2 high, for k from 0 to 5; bits 6 and 7 of the
| pixels are dropped. d5 holds $0000CCCC, d6 $0F0F0F0F; d0 is lost. In bit coordinates, as in
| planar.rs: pixel p (4 bits) and bit k (3 bits) start in long word p3 p2 at ~p1 ~p0 k2 k1 k0.
	.macro	convert6
	move.l	(%a0)+,%d0
	move.l	(%a0)+,%d1
	move.l	(%a0)+,%d2
	move.l	(%a0)+,%d3
	| p2 with k2, between neighbouring long words: planes 4 to 7 in d0 and d2, at ~p1 ~p0 ~p2 k1
	| k0, planes 0 to 3 in d1 and d3.
	merge	%d1, %d0, %d6, #4
	merge	%d3, %d2, %d6, #4
	| Planes 6 and 7 out, where k1 is 1: planes 4 and 5 of d0 go there in d2, which then holds
	| all the bits it needs at ~p1 ~p0 ~p2 ~p3 k0.
	and.l	#0x33333333,%d0
	and.l	#0x33333333,%d2
	lsl.l	#2,%d0
	or.l	%d0,%d2
	| Inside d2, three swaps: to ~p3 ~p0 ~p2 ~p1 k0, ~p3 k0 ~p2 ~p1 ~p0, k0 ~p3 ~p2 ~p1 ~p0.
	delta	%d2, %d5, %d7
	delta	%d2, #0x00aa00aa, #7
	delta	%d2, #0x0000ff00, #8
	| Planes 0 to 3, at ~p1 ~p0 ~p2 k1 k0 in long word p3: inside each to k1 ~p0 ~p2 ~p1 k0, then
	| p3 to the place of ~p0 and k0 to the place of p3, between d1 and d3, reversed.
	delta	%d1, %d5, %d7
	delta	%d3, %d5, %d7
	merge	%d3, %d1, #0x00ff00ff, #8
	merge	%d3, %d1, #0x55555555, #1
	.endm

| void hirahira_c2p16(const u8 *pixels, u16 *planes): the 8 words, one per plane.
	.section .text.hirahira_c2p16,"ax",@progbits
	.globl	hirahira_c2p16
hirahira_c2p16:
	movem.l	%d2-%d7,-(%sp)		| 6 registers: 24 bytes
	move.l	28(%sp),%a0		| pixels
	move.l	32(%sp),%a1		| planes
	moveq	#14,%d7
	convert16
	move.w	%d3,(%a1)+
	move.w	%d1,(%a1)+
	swap	%d3
	swap	%d1
	move.w	%d3,(%a1)+
	move.w	%d1,(%a1)+
	move.w	%d2,(%a1)+
	move.w	%d0,(%a1)+
	swap	%d2
	swap	%d0
	move.w	%d2,(%a1)+
	move.w	%d0,(%a1)+
	movem.l	(%sp)+,%d2-%d7
	rts

| void hirahira_c2p_row(const u8 *pixels, u32 groups, u16 *const planes[6]): `groups` groups of 16
| pixels in a row, written one word after another into the 6 planes, from the addresses in `planes`.
	.section .text.hirahira_c2p_row,"ax",@progbits
	.globl	hirahira_c2p_row
hirahira_c2p_row:
	movem.l	%d2-%d7/%a2-%a6,-(%sp)	| 11 registers: 44 bytes
	move.l	48(%sp),%a0		| pixels
	move.l	52(%sp),%d7		| groups
	move.l	56(%sp),%a6		| planes
	beq	2f
	subq.l	#1,%d7			| the counter in the high word of d7, the shift by 14 in the low
	swap	%d7
	move.w	#14,%d7
	movem.l	(%a6),%a1-%a6
	move.l	#0x0000cccc,%d5
	move.l	#0x0f0f0f0f,%d6
1:	convert6
	move.w	%d3,(%a1)+
	move.w	%d1,(%a2)+
	move.w	%d2,(%a5)+
	swap	%d3
	swap	%d1
	swap	%d2
	move.w	%d3,(%a3)+
	move.w	%d1,(%a4)+
	move.w	%d2,(%a6)+
	sub.l	#0x10000,%d7
	bcc	1b
2:	movem.l	(%sp)+,%d2-%d7/%a2-%a6
	rts

| void hirahira_light(const Lit *lit): colours through the light of a fade into the values of their
| copper instructions, as Program::set does one at a time (copper.rs, `light_slots`), and into
| their words in a real list, if there is one. Lit, in long words: the colours; their
| instructions, two words each, the one with the high bits and the one with the low ones; how
| many; the program's instructions, 6 bytes each with the value of a MOVE at 4; the level, in
| sixteenths; the veil's term of each channel; the list, or 0; the instruction before which the
| list waits for line 255; 0 if the colours are three bytes each, 1 if they are two words, the
| high nibbles and the low ones in 0RGB, as the living colours keep them (living.rs, `pack`). A
| channel through the light is its byte times the level, plus its term, a sixteenth; then its
| high and low nibbles go to the two values, in 0RGB. In the list instruction i has its value at
| word 2i + 1, two words further from the wait for line 255 on. On the stock A1200 the code is in
| Chip RAM: the loop takes 186 bytes of the 68020's 256 of cache, where LLVM's took more than 300.
|
| Registers: a0 the colours, a1 their instructions, a2 the program's, a3 the list, a4-a6 the
| terms; d0-d2 the channels, d3 the high nibbles, d4 an instruction, d5 the wait for line 255,
| d6 the level, d7 the counter, with bit 31 set for two words.
	.section .text.hirahira_light,"ax",@progbits
	.globl	hirahira_light
hirahira_light:
	movem.l	%d2-%d7/%a2-%a6,-(%sp)	| 11 registers: 44 bytes
	move.l	48(%sp),%a6		| lit
	move.l	32(%a6),%a3
	move.l	36(%a6),%d5
	move.l	(%a6)+,%a0
	move.l	(%a6)+,%a1
	move.l	(%a6)+,%d7
	tst.l	28(%a6)			| 40 bytes from the start: two words
	beq.s	0f
	bset	#31,%d7
0:	move.l	(%a6)+,%a2
	move.l	(%a6)+,%d6
	move.l	(%a6)+,%a4
	move.l	(%a6)+,%a5
	move.l	(%a6),%a6
	bra	9f
1:	tst.l	%d7
	bmi.s	5f
	moveq	#0,%d0
	move.b	(%a0)+,%d0		| red
	moveq	#0,%d1
	move.b	(%a0)+,%d1		| green
	moveq	#0,%d2
	move.b	(%a0)+,%d2		| blue
	bra.s	6f
5:	move.l	(%a0)+,%d3		| 0RGB high nibbles, 0RGB low ones
	move.l	%d3,%d0
	swap	%d0
	move.w	%d0,%d1
	move.w	%d0,%d2
	lsr.w	#4,%d0
	and.w	#0xf0,%d0
	and.w	#0xf0,%d1
	lsl.w	#4,%d2
	and.w	#0xf0,%d2
	move.w	%d3,%d4
	lsr.w	#8,%d4
	or.w	%d4,%d0			| red
	move.w	%d3,%d4
	lsr.w	#4,%d4
	and.w	#15,%d4
	or.w	%d4,%d1			| green
	and.w	#15,%d3
	or.w	%d3,%d2			| blue
6:	mulu.w	%d6,%d0
	add.w	%a4,%d0
	lsr.w	#4,%d0
	mulu.w	%d6,%d1
	add.w	%a5,%d1
	lsr.w	#4,%d1
	mulu.w	%d6,%d2
	add.w	%a6,%d2
	lsr.w	#4,%d2
	move.w	%d0,%d3
	and.w	#0xf0,%d3
	lsl.w	#4,%d3
	move.w	%d1,%d4
	and.w	#0xf0,%d4
	or.w	%d4,%d3
	move.w	%d2,%d4
	lsr.w	#4,%d4
	or.w	%d4,%d3			| the high nibbles, 0RGB
	and.w	#15,%d0
	lsl.w	#8,%d0
	and.w	#15,%d1
	lsl.w	#4,%d1
	or.w	%d1,%d0
	and.w	#15,%d2
	or.w	%d2,%d0			| the low nibbles
	moveq	#0,%d4
	move.w	(%a1)+,%d4
	move.l	%d4,%d1
	add.l	%d4,%d1
	add.l	%d4,%d1			| 3 × the instruction
	move.w	%d3,4(%a2,%d1.l*2)
	tst.l	%a3
	beq.s	3f
	cmp.l	%d5,%d4
	bcs.s	2f
	addq.l	#1,%d4			| past the wait for line 255
2:	move.w	%d3,2(%a3,%d4.l*4)
3:	moveq	#0,%d4
	move.w	(%a1)+,%d4
	move.l	%d4,%d1
	add.l	%d4,%d1
	add.l	%d4,%d1
	move.w	%d0,4(%a2,%d1.l*2)
	tst.l	%a3
	beq.s	9f
	cmp.l	%d5,%d4
	bcs.s	4f
	addq.l	#1,%d4
4:	move.w	%d0,2(%a3,%d4.l*4)
9:	dbra	%d7,1b
	movem.l	(%sp)+,%d2-%d7/%a2-%a6
	rts

| void hirahira_petal(u16 *rows, const u16 *drawing, u32 count, u32 shift, u32 clip): `count` rows of
| a petal's drawing, words of planes 0 and 1 each, into rows of a chain of 16 bytes each, from
| the word at `rows` of plane 0 and the one 8 bytes further of plane 1, shifted right by `shift`
| pixels and only where the drawing has its pixels (petals.rs, `put_rows`). Each plane takes a
| long word, the drawing's word and the next; `clip` is 0xffff0000 when that next word would be
| past the plane's four, which then stays as it is.
|
| Registers: a0 the drawing, a1 the row; d0 and d1 the two planes, d2 the mask, d3 a long word of
| the row, d5 the clip, d6 the shift, d7 the counter.
	.section .text.hirahira_petal,"ax",@progbits
	.globl	hirahira_petal
hirahira_petal:
	movem.l	%d2-%d7,-(%sp)		| 6 registers: 24 bytes
	move.l	28(%sp),%a1		| rows
	move.l	32(%sp),%a0		| drawing
	move.l	36(%sp),%d7		| count
	move.l	40(%sp),%d6		| shift
	move.l	44(%sp),%d5		| clip
	bra.s	2f
1:	moveq	#0,%d0
	move.w	(%a0)+,%d0
	swap	%d0
	lsr.l	%d6,%d0
	and.l	%d5,%d0			| plane 0
	moveq	#0,%d1
	move.w	(%a0)+,%d1
	swap	%d1
	lsr.l	%d6,%d1
	and.l	%d5,%d1			| plane 1
	move.l	%d0,%d2
	or.l	%d1,%d2
	not.l	%d2			| where the drawing has no pixels
	move.l	(%a1),%d3
	and.l	%d2,%d3
	or.l	%d0,%d3
	move.l	%d3,(%a1)
	move.l	8(%a1),%d3
	and.l	%d2,%d3
	or.l	%d1,%d3
	move.l	%d3,8(%a1)
	lea	16(%a1),%a1
2:	dbra	%d7,1b
	movem.l	(%sp)+,%d2-%d7
	rts

| The blit queue, for QBlit of graphics.library. The node is a struct bltnode (18 bytes) followed
| by four long words of our own: the next blit, the end of the blits, the task and its signals
| (blits.rs). The system calls the function with a0 = $DFF000 and a1 = the node,
| when the blitter is free, and again at the end of each blit as long as it returns non-zero;
| then it calls the cleanup. Both run in the blitter interrupt: they may change only
| d0, d1, a0 and a1.

| Writes the registers of the next blit, in the order of blitter::Blit, and starts it with
| BLTSIZH. Returns non-zero if there are more after this one.
	.section .text.hirahira_blit_next,"ax",@progbits
	.globl	hirahira_blit_next
hirahira_blit_next:
	move.l	%a2,-(%sp)
	move.l	18(%a1),%a2		| the next blit
	move.l	(%a2)+,0x40(%a0)	| BLTCON0, BLTCON1
	move.l	(%a2)+,0x44(%a0)	| BLTAFWM, BLTALWM
	move.l	(%a2)+,0x48(%a0)	| BLTCPT
	move.l	(%a2)+,0x4C(%a0)	| BLTBPT
	move.l	(%a2)+,0x50(%a0)	| BLTAPT
	move.l	(%a2)+,0x54(%a0)	| BLTDPT
	move.l	(%a2)+,0x60(%a0)	| BLTCMOD, BLTBMOD
	move.l	(%a2)+,0x64(%a0)	| BLTAMOD, BLTDMOD
	move.w	(%a2)+,0x74(%a0)	| BLTADAT
	move.w	(%a2)+,0x72(%a0)	| BLTBDAT
	move.w	(%a2)+,0x5C(%a0)	| BLTSIZV
	move.w	(%a2)+,0x5E(%a0)	| BLTSIZH: starts
	move.l	%a2,18(%a1)
	moveq	#0,%d0
	cmp.l	22(%a1),%a2
	beq.s	1f
	moveq	#1,%d0
1:	move.l	(%sp)+,%a2
	tst.l	%d0
	rts

| At the end of the last blit: Signal(task, signals) to the waiting task.
	.section .text.hirahira_blit_done,"ax",@progbits
	.globl	hirahira_blit_done
hirahira_blit_done:
	move.l	%a6,-(%sp)
	move.l	30(%a1),%d0		| the signals
	move.l	26(%a1),%a1		| the task
	move.l	4.w,%a6
	jsr	-324(%a6)		| Signal
	move.l	(%sp)+,%a6
	rts

| void *memcpy(void *dst, const void *src, usize n)
|
| In place of the one in compiler_builtins, which is weak: on m68k a u32 is aligned to 2, and it
| nearly always copied bytes or shifted words. The 68020 reads and writes longs at any address:
| the destination is aligned to 4, then 16 bytes per loop, then the longs and the bytes that
| remain; below 16 bytes, the longs and the bytes at once.
	.section .text.memcpy,"ax",@progbits
	.globl	memcpy
memcpy:
	move.l	4(%sp),%a1		| dst
	move.l	8(%sp),%a0		| src
	move.l	12(%sp),%d1		| n
	cmpi.l	#16,%d1
	bcs.s	.Lmemcpy_short
.Lmemcpy_align:
	move.w	%a1,%d0
	andi.w	#3,%d0
	beq.s	.Lmemcpy_long
	move.b	(%a0)+,(%a1)+
	subq.l	#1,%d1
	bra.s	.Lmemcpy_align
.Lmemcpy_long:
	move.l	%d1,%d0
	lsr.l	#4,%d0			| loops of 16 bytes
	andi.w	#15,%d1			| the bytes that remain
	bra.s	.Lmemcpy_next
.Lmemcpy_loop:
	move.l	(%a0)+,(%a1)+
	move.l	(%a0)+,(%a1)+
	move.l	(%a0)+,(%a1)+
	move.l	(%a0)+,(%a1)+
.Lmemcpy_next:
	subq.l	#1,%d0
	bcc.s	.Lmemcpy_loop
.Lmemcpy_short:				| below 16: the longs first, at any address, then the bytes
	move.w	%d1,%d0
	lsr.w	#2,%d0
	bra.s	.Lmemcpy_short_next
.Lmemcpy_short_long:
	move.l	(%a0)+,(%a1)+
.Lmemcpy_short_next:
	dbra	%d0,.Lmemcpy_short_long
	andi.w	#3,%d1
	bra.s	.Lmemcpy_byte_next
.Lmemcpy_byte:
	move.b	(%a0)+,(%a1)+
.Lmemcpy_byte_next:
	dbra	%d1,.Lmemcpy_byte		| here n is below 4
	move.l	4(%sp),%d0
	rts

| int memcmp(const void *a, const void *b, usize n), and bcmp, for which equal or not is enough
|
| In place of the ones in compiler_builtins, weak as well: they compared bytes with fourteen
| instructions each, and the draw compares the core's field this way, 78 bytes, every frame.
| Here sixteen bytes per turn, four per comparison, then the longs and the bytes that remain;
| where a long differs, its bytes tell which comes first. Without CMPM: with CMPM Copperline's
| emulation stopped halfway through the game.
	.section .text.memcmp,"ax",@progbits
	.globl	memcmp
	.globl	bcmp
memcmp:
bcmp:
	move.l	4(%sp),%a0		| a
	move.l	8(%sp),%a1		| b
	move.l	12(%sp),%d1		| n
	lsr.l	#4,%d1
	bra.s	.Lmemcmp_next16
.Lmemcmp_loop16:
	move.l	(%a0)+,%d0
	cmp.l	(%a1)+,%d0
	bne.s	.Lmemcmp_differ
	move.l	(%a0)+,%d0
	cmp.l	(%a1)+,%d0
	bne.s	.Lmemcmp_differ
	move.l	(%a0)+,%d0
	cmp.l	(%a1)+,%d0
	bne.s	.Lmemcmp_differ
	move.l	(%a0)+,%d0
	cmp.l	(%a1)+,%d0
	bne.s	.Lmemcmp_differ
.Lmemcmp_next16:
	subq.l	#1,%d1
	bcc.s	.Lmemcmp_loop16
	moveq	#15,%d1
	and.l	12(%sp),%d1		| the bytes left, below 16
	bra.s	.Lmemcmp_next
.Lmemcmp_loop:
	move.l	(%a0)+,%d0
	cmp.l	(%a1)+,%d0
	bne.s	.Lmemcmp_differ
.Lmemcmp_next:
	subq.l	#4,%d1
	bcc.s	.Lmemcmp_loop
	addq.l	#4,%d1			| the bytes that remain, from 0 to 3
	bra.s	.Lmemcmp_byte_next
.Lmemcmp_differ:
	subq.l	#4,%a0
	subq.l	#4,%a1
	moveq	#4,%d1
	bra.s	.Lmemcmp_byte_next
.Lmemcmp_byte:
	move.b	(%a0)+,%d0
	cmp.b	(%a1)+,%d0
	bne.s	.Lmemcmp_byte_differ
.Lmemcmp_byte_next:
	subq.l	#1,%d1
	bcc.s	.Lmemcmp_byte
	moveq	#0,%d0
	rts
.Lmemcmp_byte_differ:
	moveq	#0,%d0
	moveq	#0,%d1
	move.b	-1(%a0),%d0
	move.b	-1(%a1),%d1
	sub.l	%d1,%d0
	rts

| void *memset(void *dst, int c, usize n)
|
| Like memcpy: the destination aligned to 4, then longs with the byte repeated four times.
	.section .text.memset,"ax",@progbits
	.globl	memset
memset:
	move.l	%d2,-(%sp)
	move.l	8(%sp),%a1		| dst
	move.l	12(%sp),%d0		| c, only the low byte
	move.l	16(%sp),%d1		| n
	cmpi.l	#16,%d1
	bcs.s	.Lmemset_bytes
	andi.l	#0xff,%d0
	beq.s	.Lmemset_align		| zero is already in all four bytes
	move.w	%d0,%d2			| the byte in all four, without a multiplication
	lsl.w	#8,%d0
	or.w	%d2,%d0
	move.w	%d0,%d2
	swap	%d0
	move.w	%d2,%d0
.Lmemset_align:
	move.w	%a1,%d2
	andi.w	#3,%d2
	beq.s	.Lmemset_long
	move.b	%d0,(%a1)+
	subq.l	#1,%d1
	bra.s	.Lmemset_align
.Lmemset_long:
	move.l	%d1,%d2
	lsr.l	#4,%d2			| loops of 16 bytes
	andi.w	#15,%d1			| the bytes that remain
	bra.s	.Lmemset_next
.Lmemset_loop:
	move.l	%d0,(%a1)+
	move.l	%d0,(%a1)+
	move.l	%d0,(%a1)+
	move.l	%d0,(%a1)+
.Lmemset_next:
	subq.l	#1,%d2
	bcc.s	.Lmemset_loop
.Lmemset_bytes:
	bra.s	.Lmemset_byte_next
.Lmemset_byte:
	move.b	%d0,(%a1)+
.Lmemset_byte_next:
	dbra	%d1,.Lmemset_byte		| here n is below 16
	move.l	(%sp)+,%d2
	move.l	4(%sp),%d0
	rts

| The bare machine (bare.rs): while the game plays, the system's tasks stand still and the game
| drives the vertical blank, the copper and the blitter on its own, with its level 3 interrupt.
| The levels 2 and 6 stay the system's, for its timers on the CIAs and the expansion boards; of
| them only the keyboard's serial port comes to the game, through ciaa.resource. The others wait
| until the system has the machine again. The state is `hirahira_bare`, a `bare::State`; the
| offsets follow it, and a test in bare.rs checks them:
	.set	BARE_FIELDS,4
	.set	BARE_LOF,8
	.set	BARE_SHF,12
	.set	BARE_NODE,16
	.set	BARE_DONE,20
	.set	BARE_HEAD,24
	.set	BARE_KEYS,32
	.set	BARE_INTENA,64
	.set	BARE_VBR,68
	.set	BARE_LEVEL3,72

| u32 hirahira_bare_vbr(void): the vector base, read in supervisor mode with Supervisor().
	.section .text.hirahira_bare,"ax",@progbits
	.globl	hirahira_bare_vbr
hirahira_bare_vbr:
	movem.l	%a5-%a6,-(%sp)
	move.l	4.w,%a6
	lea	1f(%pc),%a5
	jsr	-30(%a6)		| Supervisor
	movem.l	(%sp)+,%a5-%a6
	rts
1:	movec	%vbr,%d0
	rte

| void hirahira_bare_on(void): our level 3 interrupt in place of the system's, with the vertical
| blank and the blitter; PORTS and EXTER as the system had them; the others off until
| hirahira_bare_off, their requests kept. The caller has called Forbid() and filled the lists and
| the vector base.
	.globl	hirahira_bare_on
hirahira_bare_on:
	movem.l	%a0-%a2,-(%sp)
	lea	0xDFF000,%a0
	lea	hirahira_bare,%a1
	moveq	#0,%d0
	move.w	0x1C(%a0),%d0		| INTENAR
	move.l	%d0,BARE_INTENA(%a1)
	move.w	#0x7FFF,0x9A(%a0)	| every interrupt off
	move.l	BARE_VBR(%a1),%a2
	move.l	0x6C(%a2),BARE_LEVEL3(%a1)
	move.l	#hirahira_bare_level3,0x6C(%a2)
	move.w	#0x0070,0x9C(%a0)	| forget COPER, VERTB and BLIT requests
	move.w	#0x0070,0x9C(%a0)
	clr.l	BARE_NODE(%a1)
	move.l	#1,BARE_DONE(%a1)
	move.l	#1,(%a1)		| active
	and.w	#0x2008,%d0		| EXTER and PORTS, if they were on
	or.w	#0xC060,%d0		| and ours, VERTB and BLIT
	move.w	%d0,0x9A(%a0)
	movem.l	(%sp)+,%a0-%a2
	rts

| void hirahira_bare_off(void): our interrupt off, the system's vector and interrupts back. The
| caller then calls Permit().
	.globl	hirahira_bare_off
hirahira_bare_off:
	movem.l	%a0-%a2,-(%sp)
	lea	0xDFF000,%a0
	lea	hirahira_bare,%a1
	move.w	#0x7FFF,0x9A(%a0)
	move.l	BARE_VBR(%a1),%a2
	move.l	BARE_LEVEL3(%a1),0x6C(%a2)
	clr.l	(%a1)
	move.l	BARE_INTENA(%a1),%d0
	or.w	#0x8000,%d0
	move.w	%d0,0x9A(%a0)
	movem.l	(%sp)+,%a0-%a2
	rts

| Level 3: the vertical blank and the blitter. At the vertical blank COP2LC gets the list of the
| field that begins, as the system's server does when interlaced: the copper restarts from COP1LC,
| the system's copinit, which sets the sprites, waits for line 12 and jumps to COP2LC. COP1LC is
| never written: the system does not write it again either. At the end of a blit the next blit of
| the queue starts.
hirahira_bare_level3:
	movem.l	%d0-%d1/%a0-%a3,-(%sp)
	lea	0xDFF000,%a0
	lea	hirahira_bare,%a3
	suba.l	%a2,%a2			| set at the vertical blank, for the sound
	move.w	0x1E(%a0),%d0		| INTREQR
	and.w	0x1C(%a0),%d0		| enabled ones only
	btst	#5,%d0			| VERTB
	beq.s	1f
	move.w	#0x0020,0x9C(%a0)
	move.w	#0x0020,0x9C(%a0)
	addq.l	#1,BARE_FIELDS(%a3)
	move.l	BARE_LOF(%a3),%d1
	tst.w	4(%a0)			| VPOSR: LOF in bit 15
	bmi.s	2f
	move.l	BARE_SHF(%a3),%d1
2:	move.l	%d1,0x84(%a0)		| COP2LC
	lea	1.w,%a2			| the sound after the blitter: Paula's registers can wait
1:	btst	#6,%d0			| BLIT
	beq.s	3f
	move.w	#0x0040,0x9C(%a0)
	move.w	#0x0040,0x9C(%a0)
	move.l	BARE_NODE(%a3),%d1
	beq.s	3f
	move.l	%d1,%a1
	move.l	18(%a1),%d1		| the next blit
	cmp.l	22(%a1),%d1		| the end
	beq.s	4f
	bsr	hirahira_blit_next
	bra.s	3f
4:	clr.l	BARE_NODE(%a3)
	move.l	#1,BARE_DONE(%a3)
3:	move.l	%a2,%d1			| a vertical blank: the living colours', then the sound's (audio.s)
	beq.s	5f
	jsr	hirahira_living_blank
	jsr	hirahira_audio_blank
5:	movem.l	(%sp)+,%d0-%d1/%a0-%a3
	rte

| The keyboard, in place of keyboard.device's handler while the game has the machine:
| ciaa.resource calls it for the serial port of CIA-A, with a1 the state. The code goes into the
| ring like the RAWKEY of Intuition, bit 7 set when released; the line is held low for at least
| two beam lines, the handshake the keyboard waits for.
	.globl	hirahira_bare_key
hirahira_bare_key:
	move.l	%d2,-(%sp)
	lea	0xDFF000,%a0
	move.b	0xBFEC01,%d0		| SDR
	bset	#6,0xBFEE01		| CRA: serial output, the line low
	not.b	%d0
	ror.b	#1,%d0
	move.l	BARE_HEAD(%a1),%d1
	move.b	%d0,BARE_KEYS(%a1,%d1.l)
	addq.l	#1,%d1
	moveq	#31,%d2
	and.l	%d2,%d1
	move.l	%d1,BARE_HEAD(%a1)
	moveq	#2,%d2
1:	move.b	6(%a0),%d1		| VHPOSR: the line
2:	cmp.b	6(%a0),%d1
	beq.s	2b
	dbra	%d2,1b
	bclr	#6,0xBFEE01		| the line back up
	move.l	(%sp)+,%d2
	moveq	#0,%d0
	rts

| void hirahira_bare_qblit(Node *node): runs the queue of a QBlit node without the system: the
| first blit now, the others from the blitter interrupt, then BARE_DONE.
	.globl	hirahira_bare_qblit
hirahira_bare_qblit:
	movem.l	%a0-%a1,-(%sp)
	lea	hirahira_bare,%a1
	clr.l	BARE_DONE(%a1)
	lea	0xDFF000,%a0
	tst.w	2(%a0)			| DMACONR, once more for the old Agnus
1:	btst	#6,2(%a0)		| BBUSY
	bne.s	1b
	move.l	4+8(%sp),%a1		| the node
	lea	hirahira_bare,%a0
	move.l	%a1,BARE_NODE(%a0)
	lea	0xDFF000,%a0
	| The blitter interrupt waits until the node has moved on: a short blit could end before.
	move.w	#0x0040,0x9A(%a0)
	bsr	hirahira_blit_next
	move.w	#0x8040,0x9A(%a0)
	movem.l	(%sp)+,%a0-%a1
	rts

| void hirahira_bare_wait_field(void) and void hirahira_bare_wait_done(void): the waits of the
| bare machine, for the next vertical blank and for the end of the blit queue. Between two looks
| at the state the CPU turns in a loop of its instruction cache, about 20 µs, without touching
| the bus that the blitter and the screen use.
	.section .text.hirahira_bare,"ax",@progbits
	.globl	hirahira_bare_wait_field
hirahira_bare_wait_field:
	lea	hirahira_bare,%a0
	move.l	BARE_FIELDS(%a0),%d0
1:	moveq	#39,%d1
2:	dbra	%d1,2b
	cmp.l	BARE_FIELDS(%a0),%d0
	beq.s	1b
	rts

	.globl	hirahira_bare_wait_done
hirahira_bare_wait_done:
	lea	hirahira_bare,%a0
1:	tst.l	BARE_DONE(%a0)
	bne.s	3f
	moveq	#39,%d1
2:	dbra	%d1,2b
	bra.s	1b
3:	rts

| The living colours (living.rs): at each vertical blank the field is counted. The game's loop
| serves the next field as it starts waiting for the blank; if the wave runs and the loop has not
| served one for LIVING_BEHIND fields, the function at LIVING_FIELD serves this one. The state is
| `hirahira_living`, a `living::Shared`, whose offsets living.rs checks.
	.set	LIVING_SERVED,4
	.set	LIVING_ON,8
	.set	LIVING_FIELD,10
	.set	LIVING_BEHIND,10

| hirahira_living_blank: from our level 3 on the bare machine, which keeps d0-d1/a0-a3, and from
| the server below. Changes d0, d1, a0 and a1, as the Rust function it calls.
	.section .text.hirahira_living,"ax",@progbits
	.globl	hirahira_living_blank
hirahira_living_blank:
	lea	hirahira_living,%a0
	addq.l	#1,(%a0)		| the field counted
	tst.b	LIVING_ON(%a0)
	beq.s	1f
	move.l	(%a0),%d0		| the fields since the last served: -1 if the loop served ahead
	sub.l	LIVING_SERVED(%a0),%d0
	cmp.l	#LIVING_BEHIND,%d0
	blt.s	1f
	move.l	LIVING_FIELD(%a0),%a0	| set before the wave runs
	jmp	(%a0)
1:	rts

| hirahira_living_server: the server on exec's vertical blank chain while the system runs. exec lets
| it change d0, d1, a0, a1, a5 and a6, and wants the Z flag set at the end.
	.globl	hirahira_living_server
hirahira_living_server:
	bsr.s	hirahira_living_blank
	moveq	#0,%d0
	rts

| hirahira_living_set(old, new, places, list0, list1): the words of a colour set that differ
| between two levels of the table (old and new, 16 longs: the high word of the colour, then the
| low one), written into both copper lists at their places (16 pairs of word indexes, below
| 32768). The same as living::Change::words, in a loop that fits the 68020's 256-byte cache: on
| the stock A1200 the code is in Chip RAM.
	.globl	hirahira_living_set
hirahira_living_set:
	movem.l	%d2/%d4/%a2-%a4,-(%sp)
	movem.l	24(%sp),%a0-%a4
	moveq	#15,%d4
1:	move.l	(%a0)+,%d0
	move.l	(%a1)+,%d1
	eor.l	%d1,%d0			| what changes
	beq.s	3f
	move.l	(%a2),%d2		| the place of the high word, and of the low one
	swap	%d0
	tst.w	%d0
	beq.s	2f
	swap	%d1
	swap	%d2
	move.w	%d1,(%a3,%d2.w*2)
	move.w	%d1,(%a4,%d2.w*2)
	swap	%d1
	swap	%d2
2:	swap	%d0
	tst.w	%d0
	beq.s	3f
	move.w	%d1,(%a3,%d2.w*2)
	move.w	%d1,(%a4,%d2.w*2)
3:	addq.l	#4,%a2
	dbra	%d4,1b
	movem.l	(%sp)+,%d2/%d4/%a2-%a4
	rts
