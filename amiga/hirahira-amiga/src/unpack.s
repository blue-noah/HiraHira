| The LZ decoder of the assets and of the crunched executable, in its own file: the game
| assembles it with call.s, and the stub of the crunched executable (stub.s) includes it, to unpack
| the game with the same code.
|
| u32 hirahira_unpack(State *state): the LZ decoder of the assets (unpack.rs), doing the same as
| Decoder::step. Decodes whole sequences until the stream ends or the next one does not fit in
| the output. State, in long words: the stream and its end, the output, its start and its end,
| the last distance, the low nibble left over (-1 if there is none). Returns 0 if the next
| sequence does not fit, and then the state is the one before it; 1 at the end of the stream; 2
| if the stream is broken. On the stock A1200 the code sits in Chip RAM, and the 68020 keeps 256
| bytes of it in its cache: the loop over the sequences takes 246, with what only a few sequences
| need, more than 2 literals, a length of 24 or more, the end, a broken stream, out of it. Copying
| a long at a time when a copy is long enough made the loop longer than the cache, and the
| paintings slower: the copies go one byte at a time.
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
	move.w	(%a0)+,%d1		| big-endian, at any address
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
	beq.s	.Llength		| no literals, three sequences in four
	cmp.w	#3,%d1
	beq	.Lliterals_more		| more than 2: out of the loop
.Lliterals:
	move.l	%a1,%d4
	add.l	%d1,%d4
	cmp.l	%a4,%d4
	bhi	.Lfull
	move.l	%a0,%d4
	add.l	%d1,%d4
	cmp.l	%a5,%d4
	bhi	.Lbroken
	subq.w	#1,%d1			| below 65 536
.Lcopy_literals:
	move.b	(%a0)+,(%a1)+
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
	add.l	#513,%d4
.Lcopy:
	move.l	%a1,%a2
	sub.l	%d4,%a2
	cmp.l	%a3,%a2
	bcs	.Lbroken		| from before the start of the output
	move.l	%a1,%d0
	add.l	%d1,%d0
	cmp.l	%a4,%d0
	bhi	.Lfull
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
