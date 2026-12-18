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
| - memcpy, memset and memcmp: they replace the weak ones of compiler_builtins, and work a long
|   at a time.

	.section .text._start,"ax",@progbits
	.globl	_start
_start:
	move.l	%d0,-(%sp)		| length of the arguments
	move.l	%a0,-(%sp)		| arguments
	jsr	hirahira_main
	addq.l	#8,%sp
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
| in d0-d3, d4 as scratch, the masks in d5 and d6, the shift by 14 in d7.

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
	moveq	#14,%d7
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

| void hirahira_c2p16(const u8 *pixels, u16 *planes): the 8 words, one per plane.
	.section .text.hirahira_c2p16,"ax",@progbits
	.globl	hirahira_c2p16
hirahira_c2p16:
	movem.l	%d2-%d7,-(%sp)		| 6 registers: 24 bytes
	move.l	28(%sp),%a0		| pixels
	move.l	32(%sp),%a1		| planes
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
	move.l	52(%sp),%d0		| groups
	move.l	56(%sp),%a6		| planes
	move.l	%d0,-(%sp)		| the counter, on the stack: every register is in use
	beq	2f
	movem.l	(%a6),%a1-%a6
1:	convert16
	move.w	%d3,(%a1)+
	move.w	%d1,(%a2)+
	swap	%d3
	swap	%d1
	move.w	%d3,(%a3)+
	move.w	%d1,(%a4)+
	move.w	%d2,(%a5)+
	move.w	%d0,(%a6)+
	subq.l	#1,(%sp)
	bne	1b
2:	addq.l	#4,%sp
	movem.l	(%sp)+,%d2-%d7/%a2-%a6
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

| u32 hirahira_unpack(State *state): the LZ decoder of the assets (unpack.rs), doing the same as
| Decoder::step. Decodes whole sequences until the stream ends or the next one does not fit in
| the output. State, in long words: the stream and its end, the output, its start and its end,
| the last distance, the low nibble left over (-1 if there is none). Returns 0 if the next
| sequence does not fit, and then the state is the one before it; 1 at the end of the stream; 2
| if the stream is broken. On the stock A1200 the code sits in Chip RAM: the copy loops fit in
| the 68020's instruction cache, and all the rest in little more than 300 bytes.
|
| Registers: a0 the stream, a1 the output, a2 where the copy reads from, a3 the start of the
| output, a4 its end, a5 the end of the stream, a6 the state; d0 the token, d1 the literals and
| the length, d2 the distance, d3 the nibble left over, d4 the new distance; d5, d6 and d7 the
| stream, the output and the nibble at the start of the sequence.

| The next nibble in \reg: the one left over, or the high half of a new byte.
	.macro	nibble reg
	tst.l	%d3
	bmi.s	.Lnibble_byte\@
	move.l	%d3,\reg
	moveq	#-1,%d3
	bra.s	.Lnibble_done\@
.Lnibble_byte\@:
	moveq	#0,\reg
	move.b	(%a0)+,\reg
	moveq	#15,%d3
	and.l	\reg,%d3
	lsr.l	#4,\reg
.Lnibble_done\@:
	.endm

| d1, the base, plus a nibble; if the nibble is 15, plus 15 and a byte; if the byte is 255, a word
| in place of all of it. Uses d4.
	.macro	extended
	nibble	%d4
	cmp.w	#15,%d4
	beq.s	.Lextended_byte\@
	add.l	%d4,%d1
	bra.s	.Lextended_done\@
.Lextended_byte\@:
	moveq	#0,%d4
	move.b	(%a0)+,%d4
	cmp.w	#255,%d4
	beq.s	.Lextended_word\@
	add.l	%d4,%d1
	add.l	#15,%d1
	bra.s	.Lextended_done\@
.Lextended_word\@:
	moveq	#0,%d1
	move.b	(%a0)+,%d1
	lsl.w	#8,%d1
	move.b	(%a0)+,%d1
.Lextended_done\@:
	.endm

	.section .text.hirahira_unpack,"ax",@progbits
	.globl	hirahira_unpack
hirahira_unpack:
	movem.l	%d2-%d7/%a2-%a6,-(%sp)	| 11 registers: 44 bytes
	move.l	48(%sp),%a6		| the state
	move.l	(%a6),%a0
	move.l	4(%a6),%a5
	move.l	8(%a6),%a1
	move.l	12(%a6),%a3
	move.l	16(%a6),%a4
	move.l	20(%a6),%d2
	move.l	24(%a6),%d3
.Lsequence:
	cmp.l	%a5,%a0
	bcc	.Lbroken		| the stream stops before its end
	move.l	%a0,%d5
	move.l	%a1,%d6
	move.l	%d3,%d7
	moveq	#0,%d0
	move.b	(%a0)+,%d0		| the token: OOO LL MMM
	move.l	%d0,%d1
	lsr.w	#3,%d1
	and.w	#3,%d1
	cmp.w	#3,%d1
	bne.s	.Lliterals
	extended
.Lliterals:
	tst.l	%d1
	beq.s	.Llength
	move.l	%a1,%d4
	add.l	%d1,%d4
	cmp.l	%a4,%d4
	bhi	.Lfull
	move.l	%a0,%d4
	add.l	%d1,%d4
	cmp.l	%a5,%d4
	bhi	.Lbroken
	subq.l	#1,%d1
.Lcopy_literals:
	move.b	(%a0)+,(%a1)+
	dbra	%d1,.Lcopy_literals
.Llength:
	moveq	#7,%d1
	and.l	%d0,%d1
	addq.l	#2,%d1
	cmp.w	#9,%d1
	bne.s	.Lkind
	extended
	tst.l	%d1
	beq	.Lend			| word 0: the end
	cmp.l	#1,%d1
	beq	.Lsequence		| word 1: no copy
.Lkind:
	lsr.w	#5,%d0			| the distance kind, OOO
	cmp.w	#6,%d0
	bcc.s	.Lfar
	moveq	#1,%d4
	and.l	%d0,%d4			| Z
	lsr.w	#1,%d0
	beq.s	.Lnear
	subq.w	#1,%d0
	beq.s	.Lmiddle
	nibble	%d0			| 10Z: ((nibble << 9) | (Z << 8) | byte) + 513
	add.l	%d0,%d0
	or.l	%d0,%d4
	lsl.l	#8,%d4
	move.b	(%a0)+,%d4
	add.l	#513,%d4
	bra.s	.Lcopy
.Lmiddle:				| 01Z: ((Z << 8) | byte) + 1
	lsl.w	#8,%d4
	move.b	(%a0)+,%d4
	addq.l	#1,%d4
	bra.s	.Lcopy
.Lnear:					| 00Z: ((nibble << 1) | Z) + 1
	nibble	%d0
	add.l	%d0,%d0
	or.l	%d0,%d4
	addq.l	#1,%d4
	bra.s	.Lcopy
.Lfar:
	bne.s	.Lrepeat
	moveq	#0,%d4			| 110: word + 1
	move.b	(%a0)+,%d4
	lsl.w	#8,%d4
	move.b	(%a0)+,%d4
	addq.l	#1,%d4
	bra.s	.Lcopy
.Lrepeat:				| 111: the previous distance, if any
	move.l	%d2,%d4
	beq.s	.Lbroken
.Lcopy:
	move.l	%a1,%a2
	sub.l	%d4,%a2
	cmp.l	%a3,%a2
	bcs.s	.Lbroken		| from before the start of the output
	move.l	%a1,%d0
	add.l	%d1,%d0
	cmp.l	%a4,%d0
	bhi.s	.Lfull
	move.l	%d4,%d2
	subq.l	#1,%d1
.Lcopy_bytes:				| forwards, one byte at a time: repeats if it overlaps
	move.b	(%a2)+,(%a1)+
	dbra	%d1,.Lcopy_bytes
	bra	.Lsequence
.Lfull:
	move.l	%d5,%a0
	move.l	%d6,%a1
	move.l	%d7,%d3
	moveq	#0,%d0
	bra.s	.Lsave
.Lend:
	moveq	#1,%d0
	bra.s	.Lsave
.Lbroken:
	moveq	#2,%d0
.Lsave:
	move.l	%a0,(%a6)
	move.l	%a1,8(%a6)
	move.l	%d2,20(%a6)
	move.l	%d3,24(%a6)
	movem.l	(%sp)+,%d2-%d7/%a2-%a6
	rts

| void *memcpy(void *dst, const void *src, usize n)
|
| In place of the one in compiler_builtins, which is weak: on m68k a u32 is aligned to 2, and it
| nearly always copied bytes or shifted words. The 68020 reads and writes longs at any address:
| the destination is aligned to 4, then 16 bytes per loop, then the bytes that remain.
	.section .text.memcpy,"ax",@progbits
	.globl	memcpy
memcpy:
	move.l	4(%sp),%a1		| dst
	move.l	8(%sp),%a0		| src
	move.l	12(%sp),%d1		| n
	cmpi.l	#16,%d1
	bcs.s	.Lmemcpy_bytes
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
.Lmemcpy_bytes:
	bra.s	.Lmemcpy_byte_next
.Lmemcpy_byte:
	move.b	(%a0)+,(%a1)+
.Lmemcpy_byte_next:
	dbra	%d1,.Lmemcpy_byte		| here n is below 16
	move.l	4(%sp),%d0
	rts

| int memcmp(const void *a, const void *b, usize n), and bcmp, for which equal or not is enough
|
| In place of the ones in compiler_builtins, weak as well: they compared bytes with fourteen
| instructions each, and the draw compares the core's field this way, 78 bytes, every frame.
| Here four bytes per comparison, then the bytes that remain; where a long differs, its bytes
| tell which comes first. Without CMPM: with CMPM Copperline's emulation stopped halfway through
| the game.
	.section .text.memcmp,"ax",@progbits
	.globl	memcmp
	.globl	bcmp
memcmp:
bcmp:
	move.l	4(%sp),%a0		| a
	move.l	8(%sp),%a1		| b
	move.l	12(%sp),%d1		| n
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
	mulu.l	#0x01010101,%d0		| the byte in all four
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

| The bare machine (bare.rs): while the game plays, the system is stopped and the game drives the
| chipset on its own. Its interrupts are those of the level 3 (the vertical blank and the
| blitter) and of the level 2 (the keyboard on CIA-A), with the system's vectors put back at the
| end. The state is `hirahira_bare`, a `bare::State`; the offsets follow it:
	.set	BARE_FIELDS,4
	.set	BARE_LOF,8
	.set	BARE_SHF,12
	.set	BARE_NODE,16
	.set	BARE_DONE,20
	.set	BARE_PENDING,24
	.set	BARE_BPLCON3,28
	.set	BARE_HEAD,32
	.set	BARE_KEYS,40
	.set	BARE_PALETTE,72
	.set	BARE_INTENA,328
	.set	BARE_VBR,332
	.set	BARE_LEVEL2,336
	.set	BARE_LEVEL3,340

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

| void hirahira_bare_on(void): stops the system's interrupts and puts ours in their place. The
| caller has called Forbid() and filled the lists, BPLCON3 and the vector base.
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
	move.l	0x68(%a2),BARE_LEVEL2(%a1)
	move.l	0x6C(%a2),BARE_LEVEL3(%a1)
	lea	hirahira_bare_level2(%pc),%a0
	move.l	%a0,0x68(%a2)
	lea	hirahira_bare_level3(%pc),%a0
	move.l	%a0,0x6C(%a2)
	lea	0xDFF000,%a0
	move.w	#0x0078,0x9C(%a0)	| forget PORTS, COPER, VERTB and BLIT requests
	move.w	#0x0078,0x9C(%a0)
	clr.l	BARE_NODE(%a1)
	move.l	#1,BARE_DONE(%a1)
	move.l	#1,(%a1)		| active
	move.w	#0xC068,0x9A(%a0)	| on: PORTS, VERTB and BLIT
	movem.l	(%sp)+,%a0-%a2
	rts

| void hirahira_bare_off(void): our interrupts off, the system's vectors and interrupts back.
| The caller then calls Permit().
	.globl	hirahira_bare_off
hirahira_bare_off:
	movem.l	%a0-%a2,-(%sp)
	lea	0xDFF000,%a0
	lea	hirahira_bare,%a1
	move.w	#0x7FFF,0x9A(%a0)
	move.l	BARE_VBR(%a1),%a2
	move.l	BARE_LEVEL2(%a1),0x68(%a2)
	move.l	BARE_LEVEL3(%a1),0x6C(%a2)
	clr.l	(%a1)
	move.l	BARE_INTENA(%a1),%d0
	or.w	#0x8000,%d0
	move.w	%d0,0x9A(%a0)
	movem.l	(%sp)+,%a0-%a2
	rts

| Level 3: the vertical blank and the blitter. At the vertical blank the copper restarts from
| the list of the field that begins, as the system does when interlaced, and takes the pending
| colours; at the end of a blit the next blit of the queue starts.
hirahira_bare_level3:
	movem.l	%d0-%d2/%a0-%a3,-(%sp)
	lea	0xDFF000,%a0
	lea	hirahira_bare,%a1
	move.w	0x1E(%a0),%d0		| INTREQR
	and.w	0x1C(%a0),%d0		| enabled ones only
	btst	#5,%d0			| VERTB
	beq.s	3f
	move.w	#0x0020,0x9C(%a0)
	move.w	#0x0020,0x9C(%a0)
	addq.l	#1,BARE_FIELDS(%a1)
	move.l	BARE_LOF(%a1),%d1
	tst.w	4(%a0)			| VPOSR: LOF in bit 15
	bmi.s	1f
	move.l	BARE_SHF(%a1),%d1
1:	move.l	%d1,0x80(%a0)		| COP1LC
	move.w	%d1,0x88(%a0)		| COPJMP1: from it now
	tst.l	BARE_PENDING(%a1)
	beq.s	3f
	clr.l	BARE_PENDING(%a1)
	lea	BARE_PALETTE(%a1),%a2
	move.l	BARE_BPLCON3(%a1),%d1
	bsr.s	4f			| bank 0, high and low nibbles
	or.w	#0x2000,%d1
	bsr.s	4f			| bank 1
	move.l	BARE_BPLCON3(%a1),%d1
	move.w	%d1,0x106(%a0)
3:	btst	#6,%d0			| BLIT
	beq.s	2f
	move.w	#0x0040,0x9C(%a0)
	move.w	#0x0040,0x9C(%a0)
	move.l	BARE_NODE(%a1),%d1
	beq.s	2f
	move.l	%a1,%a3
	move.l	%d1,%a1
	move.l	18(%a1),%d1		| the next blit
	cmp.l	22(%a1),%d1		| the end
	beq.s	5f
	bsr	hirahira_blit_next
	bra.s	2f
5:	clr.l	BARE_NODE(%a3)
	move.l	#1,BARE_DONE(%a3)
2:	movem.l	(%sp)+,%d0-%d2/%a0-%a3
	rte
| 32 colours from a2, high then low nibbles, in the bank of d1.
4:	move.w	%d1,0x106(%a0)		| BPLCON3, LOCT off
	lea	0x180(%a0),%a3
	moveq	#31,%d2
6:	move.w	(%a2)+,(%a3)+
	dbra	%d2,6b
	bset	#9,%d1
	move.w	%d1,0x106(%a0)		| LOCT on
	lea	0x180(%a0),%a3
	moveq	#31,%d2
7:	move.w	(%a2)+,(%a3)+
	dbra	%d2,7b
	bclr	#9,%d1
	rts

| Level 2: a key from the keyboard, through the serial port of CIA-A. The code goes into the ring
| like the RAWKEY of Intuition, bit 7 set when released; the line is held low for at least two
| beam lines, the handshake the keyboard waits for.
hirahira_bare_level2:
	movem.l	%d0-%d2/%a0-%a1,-(%sp)
	lea	0xDFF000,%a0
	move.w	0x1E(%a0),%d0
	btst	#3,%d0			| PORTS
	beq.s	2f
	move.b	0xBFED01,%d0		| CIA-A ICR, read clears it
	btst	#3,%d0			| SP
	beq.s	1f
	move.b	0xBFEC01,%d1		| SDR
	bset	#6,0xBFEE01		| CRA: serial output, the line low
	not.b	%d1
	ror.b	#1,%d1
	lea	hirahira_bare,%a1
	move.l	BARE_HEAD(%a1),%d2
	move.b	%d1,BARE_KEYS(%a1,%d2.l)
	addq.l	#1,%d2
	and.l	#31,%d2
	move.l	%d2,BARE_HEAD(%a1)
	moveq	#2,%d2
3:	move.b	6(%a0),%d1		| VHPOSR: the line
4:	cmp.b	6(%a0),%d1
	beq.s	4b
	dbra	%d2,3b
	bclr	#6,0xBFEE01		| the line back up
1:	move.w	#0x0008,0x9C(%a0)
	move.w	#0x0008,0x9C(%a0)
2:	movem.l	(%sp)+,%d0-%d2/%a0-%a1
	rte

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

| void hirahira_copy_longs(u32 *destination, const u32 *source, u32 longs): a long at a time,
| four per turn. The Rust loop it replaces cost ten instructions per long: the m68k backend of
| LLVM uses neither (a0)+ nor addq.
	.section .text.hirahira_copy_longs,"ax",@progbits
	.globl	hirahira_copy_longs
hirahira_copy_longs:
	movem.l	4(%sp),%a0-%a1		| a0 the destination, a1 the source
	move.l	12(%sp),%d0
	move.l	%d0,%d1
	and.w	#3,%d1
	lsr.l	#2,%d0
	bra.s	2f
1:	move.l	(%a1)+,(%a0)+
	move.l	(%a1)+,(%a0)+
	move.l	(%a1)+,(%a0)+
	move.l	(%a1)+,(%a0)+
2:	subq.l	#1,%d0
	bpl.s	1b
	bra.s	4f
3:	move.l	(%a1)+,(%a0)+
4:	dbra	%d1,3b
	rts

| void hirahira_put_rows(u16 *chain, const u16 *strip, u32 rows, u32 stride, u32 plane): the
| rows of a sprite piece (sprites.rs, Chain::put), 4 words of a plane and 4 of the next.
	.section .text.hirahira_put_rows,"ax",@progbits
	.globl	hirahira_put_rows
hirahira_put_rows:
	move.l	%d2,-(%sp)
	movem.l	8(%sp),%a0-%a1		| a0 the chain, a1 the strip
	movem.l	16(%sp),%d0-%d2		| rows, stride, plane
	bra.s	2f
1:	move.l	(%a1),(%a0)+
	move.l	4(%a1),(%a0)+
	move.l	0(%a1,%d2.l),(%a0)+
	move.l	4(%a1,%d2.l),(%a0)+
	add.l	%d1,%a1
2:	subq.l	#1,%d0
	bpl.s	1b
	move.l	(%sp)+,%d2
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
