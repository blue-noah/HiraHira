| The decoder of the paintings' stream, the LZ of unpack.s with its tokens and literals in Huffman
| codes (coded.rs).
|
| u32 hirahira_coded(State *state): does the same as Decoder::step of coded.rs. Decodes until the
| stream ends or what comes next does not fit in the output. State, in long words: the rest of the
| sequences; the output, its start and its end; the codes, the next bit and how many
| there are; the tables; the last distance; the low nibble left over (-1 if there is none); what
| waits (0 a sequence, 1 literals, 2 a copy), and its token, its length and its distance. Returns
| 0 if what comes next does not fit, and then it waits in the state; 1 at the end of the stream; 2
| if the stream is broken. The loop over the sequences takes 252 bytes of the 68020's 256 of cache.
|
| Registers: a0 the rest, a1 the output, a2 where the copy reads from, a3 the start of the output,
| a4 its end, a5 the codes, a6 the tables; d0 the token, d1 the literals and the length, d2 the
| distance, d3 the nibble left over, d4 the new distance, d5 the next bit, d6 the length of a code,
| d7 how many bits there are; on the stack, above the registers, the state.
|
| Only the codes are checked against their end, and only before a token: past it, a broken stream
| reads at most what fills the output, and the caller, who looks at where it stopped, refuses it.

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
	move.w	(%a0)+,%d1		| big-endian, at any address
.Lextended_done\@:
	.endm

| The symbol of the next code in \reg, from the table \table; the length of the code in \length.
	.macro	symbol reg, table, length
	bfextu	(%a5){%d5:11},\reg
	move.w	(\table,\reg\().l*2),\reg
	moveq	#31,\length
	and.w	\reg,\length
	add.l	\length,%d5
	lsr.w	#8,\reg
	.endm

	.section .text.hirahira_coded,"ax",@progbits
	.globl	hirahira_coded
hirahira_coded:
	movem.l	%d2-%d7/%a2-%a6,-(%sp)	| 11 registers: 44 bytes
	move.l	48(%sp),%a2		| the state
	move.l	(%a2)+,%a0
	move.l	(%a2)+,%a1
	move.l	(%a2)+,%a3
	move.l	(%a2)+,%a4
	move.l	(%a2)+,%a5
	move.l	(%a2)+,%d5
	move.l	(%a2)+,%d7
	move.l	(%a2)+,%a6
	move.l	(%a2)+,%d2
	move.l	(%a2)+,%d3
	move.l	(%a2)+,%d6
	move.l	(%a2)+,%d0
	move.l	(%a2)+,%d1
	move.l	(%a2),%d4
	subq.l	#1,%d6
	beq.s	.Lliterals		| literals wait
	bpl	.Lcopy			| a copy waits
	.balign	4, 0x4e71		| nop: the loop from the start of a cache line
.Lsequence:
	cmp.l	%d7,%d5
	bcc	.Lbroken		| the codes stop before the end
	symbol	%d0,%a6,%d1		| the token: OOO LL MMM
	bfextu	%d0{#27:#2},%d1
	beq.s	.Llength		| no literals, three sequences in four
	cmp.w	#3,%d1
	beq	.Lliterals_more		| more than 2: out of the loop
.Lliterals:
	move.l	%a1,%d4
	add.l	%d1,%d4
	cmp.l	%a4,%d4
	bhi	.Lfull_literals
	lea	4096(%a6),%a2		| the table of the literals
	subq.w	#1,%d1			| below 65 536
.Lcopy_literals:
	symbol	%d4,%a2,%d6
	move.b	%d4,(%a1)+
	dbra	%d1,.Lcopy_literals
.Llength:
	moveq	#7,%d1
	and.l	%d0,%d1
	addq.l	#2,%d1
	cmp.w	#9,%d1
	bne.s	.Lkind
	nibble	%d4			| 9 plus a nibble; if it is 15, out of the loop
	cmp.w	#15,%d4
	beq	.Llength_more
	add.l	%d4,%d1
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
	nibble	%d0			| 10Z, half the sequences: ((nibble << 9) | (Z << 8) | byte) + 513
	add.l	%d0,%d0
	or.l	%d0,%d4
	lsl.l	#8,%d4
	move.b	(%a0)+,%d4
	add.w	#513,%d4		| at most 8704
.Lcopy:
	move.l	%a1,%a2
	sub.l	%d4,%a2
	cmp.l	%a3,%a2
	bcs	.Lbroken		| from before the start of the output
	move.l	%a1,%d0
	add.l	%d1,%d0
	cmp.l	%a4,%d0
	bhi	.Lfull_copy
	move.l	%d4,%d2
	subq.w	#1,%d1			| below 65 536
.Lcopy_bytes:				| forwards, one byte at a time: repeats if it overlaps
	move.b	(%a2)+,(%a1)+
	dbra	%d1,.Lcopy_bytes
	bra	.Lsequence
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
	moveq	#0,%d4			| 110: word + 1, at any address
	move.w	(%a0)+,%d4
	addq.l	#1,%d4
	bra.s	.Lcopy
.Lrepeat:				| 111: the previous distance, if any
	move.l	%d2,%d4
	bne.s	.Lcopy
	bra	.Lbroken

| Out of the loop, so that the loop fits in the 68020's 256 bytes of cache: what only a few
| sequences need.
.Lliterals_more:
	extended
	tst.l	%d1
	beq	.Llength
	bra	.Lliterals
.Llength_more:				| 24 plus a byte; if it is 255, a word in place of all of it
	moveq	#0,%d4
	move.b	(%a0)+,%d4
	cmp.w	#255,%d4
	beq.s	1f
	add.l	%d4,%d1
	add.l	#15,%d1
	bra	.Lkind
1:	moveq	#0,%d1
	move.w	(%a0)+,%d1		| big-endian, at any address
	beq.s	.Lend			| word 0: the end
	cmp.l	#1,%d1
	beq	.Lsequence		| word 1: no copy
	bra	.Lkind
.Lfull_literals:
	moveq	#1,%d6			| d0 and d1 wait
	bra.s	.Lfull
.Lfull_copy:
	moveq	#2,%d6			| d1 and d4 wait
.Lfull:
	move.l	48(%sp),%a2
	lea	40(%a2),%a2
	move.l	%d6,(%a2)+
	move.l	%d0,(%a2)+
	move.l	%d1,(%a2)+
	move.l	%d4,(%a2)
	moveq	#0,%d0
	bra.s	.Lsave
.Lend:
	moveq	#1,%d0
	bra.s	.Lsave
.Lbroken:
	moveq	#2,%d0
.Lsave:
	move.l	48(%sp),%a2
	move.l	%a0,(%a2)
	move.l	%a1,4(%a2)
	move.l	%d5,20(%a2)
	move.l	%d2,32(%a2)
	move.l	%d3,36(%a2)
	movem.l	(%sp)+,%d2-%d7/%a2-%a6
	rts
