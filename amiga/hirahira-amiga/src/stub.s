| The stub of the crunched executable (crates/hirahira_assets/src/amiga/crunch.rs, which describes
| the payload). AmigaDOS loads two hunks, this code and the payload, and starts here with the
| arguments in d0 and a0, from the CLI, the Startup-Sequence or the Workbench alike. The stub:
|
| 1. allocates every hunk of the game with its memory type, cleared, from the top of memory, and
|    unpacks its bytes into it with the decoder of the assets (unpack.s, included below);
| 2. applies the relocations and clears the caches;
| 3. takes the payload out of its own segment list and gives it back with UnLoadSeg;
| 4. calls the game's first hunk with the registers AmigaDOS gave, and when the game returns frees
|    its hunks and returns the game's code. From the Workbench the game replies to the message
|    inside Forbid, so this code is still in memory when the game comes back to it.
|
| If a hunk cannot be allocated or unpacked, everything allocated is freed, the CLI is told, the
| Workbench message is answered, and the stub returns 20.
|
| Position-independent: assembled on its own, linked with stub.ld and copied as raw bytes into the
| first hunk of the crunched executable. 68020 or later, like the game.

	.equ	FORBID, -132
	.equ	ALLOC_MEM, -198
	.equ	FREE_MEM, -210
	.equ	FIND_TASK, -294
	.equ	GET_MSG, -372
	.equ	REPLY_MSG, -378
	.equ	WAIT_PORT, -384
	.equ	CLOSE_LIBRARY, -414
	.equ	OPEN_LIBRARY, -552
	.equ	CACHE_CLEAR_U, -636
	.equ	UNLOAD_SEG, -156
	.equ	PUT_STR, -948
	.equ	PR_MSGPORT, 92
	.equ	PR_CLI, 172
	.equ	MAX_HUNKS, 16
	| MEMF_PUBLIC, MEMF_CLEAR and MEMF_REVERSE; MEMF_CHIP and MEMF_FAST from the hunk's bits.
	.equ	MEMF_HUNK, 0x00050001
	.equ	MEMF_CHIP, 2
	.equ	MEMF_FAST, 4
	| The stack: the table of the hunks, their addresses then their sizes, above the registers
	| AmigaDOS gave.
	.equ	TABLE, MAX_HUNKS * 8
	.equ	SIZES, MAX_HUNKS * 4

	.section .text.stub,"ax",@progbits
	.globl	_start
_start:
	movem.l	%d0-%d7/%a0-%a6,-(%sp)	| 60 bytes: d0 and a0 are the arguments
	lea	-TABLE(%sp),%sp
	move.l	%sp,%a4			| a4: the table
	moveq	#MAX_HUNKS*2-1,%d0
1:	clr.l	(%a4,%d0.w*4)
	dbra	%d0,1b
	bsr	note
	move.l	_start-4(%pc),%d0	| the next segment, the payload's, a BPTR
	lsl.l	#2,%d0
	move.l	%d0,%a5
	addq.l	#4,%a5			| a5: the payload
	move.l	4.w,%a6
	move.l	(%a5)+,%d7		| d7: the hunks
	lea	(%a5,%d7.l*8),%a3	| a3: the streams, then the relocations
	moveq	#0,%d6			| d6: the hunk
.Lhunk:
	cmp.l	%d7,%d6
	bcc	.Lrelocate
	move.l	(%a5,%d6.l*8),%d2	| the size in long words, with the memory bits
	move.l	%d2,%d3
	and.l	#0x3FFFFFFF,%d3
	lsl.l	#2,%d3
	addq.l	#8,%d3			| d3: the bytes, with the eight of a segment's head
	move.l	%d3,%d0
	move.l	#MEMF_HUNK,%d1
	btst	#30,%d2
	beq.s	2f
	or.w	#MEMF_CHIP,%d1
2:	btst	#31,%d2
	beq.s	3f
	or.w	#MEMF_FAST,%d1
3:	jsr	ALLOC_MEM(%a6)
	tst.l	%d0
	beq	.Lfail
	move.l	%d3,SIZES(%a4,%d6.l*4)
	move.l	%d0,%a0
	move.l	%d3,(%a0)		| a segment's head, as LoadSeg writes it: the size, no next
	addq.l	#8,%d0
	subq.l	#8,%d3
	move.l	%d0,(%a4,%d6.l*4)
	move.l	4(%a5,%d6.l*8),%d1	| the bytes of the stream
	beq.s	.Lnext
	| The decoder's state: the stream and its end, the output, its start and its end, the last
	| distance, no nibble left over.
	moveq	#-1,%d2
	move.l	%d2,-(%sp)
	clr.l	-(%sp)
	move.l	%d0,%d2
	add.l	%d3,%d2
	move.l	%d2,-(%sp)
	move.l	%d0,-(%sp)
	move.l	%d0,-(%sp)
	pea	(%a3,%d1.l)
	move.l	%a3,-(%sp)
	move.l	%sp,-(%sp)
	bsr.l	hirahira_unpack
	lea	32(%sp),%sp
	cmp.l	#1,%d0
	bne	.Lfail			| broken, or longer than the hunk
	move.l	4(%a5,%d6.l*8),%d1
	addq.l	#1,%d1
	and.w	#0xFFFE,%d1
	add.l	%d1,%a3			| padded to an even length
.Lnext:
	addq.l	#1,%d6
	bra	.Lhunk

| The groups: the hunk to patch, the hunk pointed to, the count, the steps.
.Lrelocate:
	moveq	#0,%d0
	move.w	(%a3)+,%d0
	cmp.w	#0xFFFF,%d0
	beq.s	.Lrun
	move.l	(%a4,%d0.l*4),%a0	| a0: the long word to patch
	move.w	(%a3)+,%d0
	move.l	(%a4,%d0.l*4),%d2	| d2: the address of the hunk pointed to
	moveq	#0,%d3
	move.w	(%a3)+,%d3
	bra.s	.Lcount
.Lstep:
	moveq	#0,%d1
	move.b	(%a3)+,%d1
	beq.s	.Llong
	add.l	%d1,%d1
	add.l	%d1,%a0
	bra.s	.Lpatch
.Llong:
	move.b	(%a3)+,%d1		| four bytes, big-endian, at any address
	lsl.l	#8,%d1
	move.b	(%a3)+,%d1
	lsl.l	#8,%d1
	move.b	(%a3)+,%d1
	lsl.l	#8,%d1
	move.b	(%a3)+,%d1
	add.l	%d1,%a0
.Lpatch:
	add.l	%d2,(%a0)
.Lcount:
	dbra	%d3,.Lstep
	move.l	%a3,%d0
	addq.l	#1,%d0
	and.w	#0xFFFE,%d0
	move.l	%d0,%a3			| the group padded to an even length
	bra.s	.Lrelocate

.Lrun:
	jsr	CACHE_CLEAR_U(%a6)
	| The payload out of the segment list, back to the system: AmigaDOS unloads only this hunk.
	lea	_start-4(%pc),%a0
	move.l	(%a0),%d5
	clr.l	(%a0)
	bsr	open_dos
	beq.s	4f
	move.l	%d5,%d1
	jsr	UNLOAD_SEG(%a6)
	bsr	close_dos
	| Into the game, with the registers AmigaDOS gave; it returns to .Lreturned.
4:	pea	.Lreturned(%pc)
	move.l	4(%sp),-(%sp)		| the first hunk
	movem.l	8+TABLE(%sp),%d0-%d7/%a0-%a6
	rts
.Lreturned:
	move.l	%d0,TABLE(%sp)		| the game's code, in place of the d0 it was given
	move.l	4.w,%a6
	bsr.s	free_hunks
	lea	TABLE(%sp),%sp
	movem.l	(%sp)+,%d0-%d7/%a0-%a6
	rts

| Nothing allocated or unpacked as it should: everything freed, the CLI told, the Workbench
| answered, 20.
.Lfail:
	bsr.s	free_hunks
	sub.l	%a1,%a1
	jsr	FIND_TASK(%a6)
	move.l	%d0,%a2
	tst.l	PR_CLI(%a2)
	beq.s	5f
	bsr.s	open_dos
	beq.s	6f
	lea	message(%pc),%a0
	move.l	%a0,%d1
	jsr	PUT_STR(%a6)
	bsr.s	close_dos
	bra.s	6f
5:	lea	PR_MSGPORT(%a2),%a0
	jsr	WAIT_PORT(%a6)
	lea	PR_MSGPORT(%a2),%a0
	jsr	GET_MSG(%a6)
	move.l	%d0,%a2
	jsr	FORBID(%a6)
	move.l	%a2,%a1
	jsr	REPLY_MSG(%a6)
6:	moveq	#20,%d0
	move.l	%d0,TABLE(%sp)
	lea	TABLE(%sp),%sp
	movem.l	(%sp)+,%d0-%d7/%a0-%a6
	rts

| Frees the hunks of the table, 4(sp) once called; a6 is exec.
free_hunks:
	moveq	#0,%d6
1:	move.l	4(%sp,%d6.l*4),%d0
	beq.s	2f
	subq.l	#8,%d0
	move.l	%d0,%a1
	move.l	4+SIZES(%sp,%d6.l*4),%d0
	jsr	FREE_MEM(%a6)
2:	addq.l	#1,%d6
	cmp.w	#MAX_HUNKS,%d6
	bcs.s	1b
	rts

| a6 = dos.library, with the flags of its test; from exec.
open_dos:
	move.l	4.w,%a6
	lea	dos_name(%pc),%a1
	moveq	#36,%d0
	jsr	OPEN_LIBRARY(%a6)
	tst.l	%d0
	beq.s	1f
	move.l	%d0,%a6
	rts
1:	move.l	4.w,%a6
	moveq	#0,%d0
	rts

| Back to exec, closing dos.library in a6.
close_dos:
	move.l	%a6,%a1
	move.l	4.w,%a6
	jmp	CLOSE_LIBRARY(%a6)

| Notes for the timeline of the start (trace.rs), into the d1-d4 the game is given: "HHST", the low
| 32 bits of the EClock and the free Chip and Fast RAM, with the payload's hunk counted as free, in
| Fast RAM if the machine has some. Without timer.device they stay what AmigaDOS gave.
	.equ	FIND_NAME, -276
	.equ	AVAIL_MEM, -216
	.equ	READ_ECLOCK, -60
	.equ	DEVICE_LIST, 350
	.equ	NOTES, 4+TABLE+4
note:
	move.l	4.w,%a6
	lea	DEVICE_LIST(%a6),%a0
	lea	timer_name(%pc),%a1
	jsr	FIND_NAME(%a6)
	tst.l	%d0
	beq.s	1f
	move.l	%d0,%a6
	lea	NOTES(%sp),%a0
	jsr	READ_ECLOCK(%a6)	| the high word where the mark goes, the low one after it
	move.l	#0x48485354,NOTES(%sp)
	move.l	4.w,%a6
	moveq	#MEMF_CHIP,%d1
	jsr	AVAIL_MEM(%a6)
	move.l	%d0,NOTES+8(%sp)
	moveq	#MEMF_FAST,%d1
	jsr	AVAIL_MEM(%a6)
	move.l	_start-4(%pc),%d1
	lsl.l	#2,%d1
	move.l	%d1,%a1
	move.l	-(%a1),%d1		| the bytes of the payload's hunk
	lea	NOTES+8(%sp),%a0
	move.l	%d0,4(%a0)
	beq.s	2f
	addq.l	#4,%a0
2:	add.l	%d1,(%a0)
1:	rts

timer_name:
	.asciz	"timer.device"
dos_name:
	.asciz	"dos.library"
message:
	.asciz	"HiraHira cannot be unpacked: it needs more memory.\n"
	.balign	4

	.include "unpack.s"
	.balign	4
