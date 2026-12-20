| HiraHira for Amiga: the sound's field at the vertical blank, and the notes' field
| (hirahira-amiga/src/paula.rs and sound.rs). On the stock A1200 the code runs from Chip RAM,
| where every instruction is read on the bus the video and the blitter use: these are the paths
| the sound runs fifty times a second, written short.
|
| - hirahira_audio_blank: a field of the sound, from the game's own level 3 interrupt on the bare
|   machine, which keeps d0, d1 and a0-a3 itself.
| - hirahira_audio_server: the server on exec's vertical blank chain while the system runs. exec
|   lets a server change d0, d1, a0, a1, a5 and a6, and wants the Z flag set at the end, so that
|   the chain goes on to the servers after it.
| - hirahira_audio_write: Paula's registers from the game's loop, once its chains are in place.
|
| Both interrupts are short when the sound is off or the game's loop is waiting for the blank, the
| common case: right after the blank the loop puts its chains in place, and every microsecond
| there makes the whole loop later. On the stock A1200 the two calls at each blank, with their
| registers saved, cost the calm about 13 skipped fields even with the sound off.
| - hirahira_notes: the field of the four notes, for Engine::advance.

| The shared state of paula.rs (Shared), and in it the engine (Engine): paula.rs checks these
| offsets when the game is built, a test in sound.rs those of the engine and of a note.
	.set	BLANKS,0
	.set	ADVANCED,4
	.set	CAUGHT,8
	.set	BANK,12
	.set	WRITTEN,16
	.set	ON,20
	.set	BUSY,21
	.set	WAITING,22
	.set	ENGINE,24
	.set	CHANGED,ENGINE+336
	.set	FALLBACK,10
| A note (Note in sound.rs), and Stage and Dma: Decay 0, Attack 1, Hold 2, Release 3; Off 0,
| Struck 1, Starting 2, On 3.
	.set	LEVEL,0
	.set	PEAK,4
	.set	STEP,8
	.set	COUNT,12
	.set	HOLD,16
	.set	DECAY,20
	.set	AGE,24
	.set	INSTRUMENT,28
	.set	PERIOD,32
	.set	STEADY,36
	.set	VIBRATO,44
	.set	TREMOLO,56
	.set	START,68
	.set	WORDS,72
	.set	OUT,74
	.set	PRIORITY,78
	.set	STAGE,79
	.set	DMA,80
	.set	NOTE,84

	.section .text.hirahira_audio,"ax",@progbits
	.globl	hirahira_audio_blank
hirahira_audio_blank:
	lea	hirahira_shared,%a0
	tst.b	ON(%a0)
	beq.s	1f
	tst.b	WAITING(%a0)		| the loop writes after its chains: the blank counted, no more
	beq.s	2f
	addq.l	#1,BLANKS(%a0)
1:	rts
2:	movem.l	%d2-%d4,-(%sp)
	bsr.s	.Ltick
	movem.l	(%sp)+,%d2-%d4
	rts

	.globl	hirahira_audio_server
hirahira_audio_server:
	lea	hirahira_shared,%a0
	tst.b	ON(%a0)
	beq.s	1f
	tst.b	WAITING(%a0)
	beq.s	2f
	addq.l	#1,BLANKS(%a0)
1:	moveq	#0,%d0
	rts
2:	movem.l	%d2-%d4/%a2,-(%sp)
	bsr.s	.Ltick
	movem.l	(%sp)+,%d2-%d4/%a2
	moveq	#0,%d0
	rts

| The field, when the game's loop is not waiting for this blank to put its chains in place: the
| vertical blank counted; if the loop has left the engine FALLBACK fields behind,
| hirahira_audio_catch moves it on by one; then, if the engine has changed anything and the game's
| loop has not written Paula's registers in the field before (hirahira_audio_write), the
| registers. Right after the blank the game puts the chains of the sprites in place, before
| the beam reaches them: while its loop keeps up, it writes the registers itself after them, and
| the interrupt stays short. Both callers have found the sound on and the loop not waiting, with
| the shared state in a0. d0-d4 and a0-a2 are free.
.Ltick:
	addq.l	#1,BLANKS(%a0)
	tst.b	BUSY(%a0)
	bne	.Ldone
	move.l	BLANKS(%a0),%d0
	sub.l	ADVANCED(%a0),%d0
	sub.l	CAUGHT(%a0),%d0
	moveq	#FALLBACK,%d1
	cmp.l	%d1,%d0
	bcs.s	1f
	jsr	hirahira_audio_catch
	lea	hirahira_shared,%a0
1:	tst.b	CHANGED(%a0)
	beq	.Ldone
	move.l	BLANKS(%a0),%d0
	sub.l	WRITTEN(%a0),%d0
	subq.l	#2,%d0
	bcs	.Ldone			| the game wrote them in the field before
	lea	0xDFF000,%a2
| Paula's registers as Engine::registers says, with the shared state in a0 and the chipset's in
| a2: first the DMA off of the notes struck, with their loops, and of those ended; then the
| periods and the volumes; then the DMA on of the notes struck at the field before.
.Lregisters:
	clr.b	CHANGED(%a0)
	lea	ENGINE(%a0),%a1		| the first note
	moveq	#0,%d2			| the channels off
	moveq	#0,%d3			| the channels on
	moveq	#1,%d0			| this channel's bit
	moveq	#3,%d4			| the channels left
2:	move.b	DMA(%a1),%d1
	subq.b	#1,%d1
	bne.s	3f
	or.w	%d0,%d2			| Struck: off, with its loop; on at the next field
	move.b	#2,DMA(%a1)
	move.b	#1,CHANGED(%a0)	| a Rust bool: 1
	bra.s	5f
3:	subq.b	#1,%d1
	bne.s	4f
	or.w	%d0,%d3			| Starting: on
	move.b	#3,DMA(%a1)
	bra.s	5f
4:	subq.b	#1,%d1
	bne.s	5f
	tst.b	PRIORITY(%a1)
	bne.s	5f
	or.w	%d0,%d2			| On, and ended: off
	clr.b	DMA(%a1)
5:	lea	NOTE(%a1),%a1
	add.w	%d0,%d0
	dbra	%d4,2b
	tst.w	%d2
	beq.s	6f
	move.w	%d2,0x96(%a2)		| DMACON: off
6:	move.l	BANK(%a0),%d4
	lea	ENGINE(%a0),%a1
	lea	0xA0(%a2),%a2		| AUD0LC
	moveq	#3,%d0			| the channels left
7:	lsr.w	#1,%d2			| this channel's bit of the channels off
	bcc.s	9f
	cmp.b	#2,DMA(%a1)		| off because struck: its loop, its first period, silent
	bne.s	9f
	tst.w	WORDS(%a1)
	beq.s	8f
	move.l	START(%a1),%d1
	add.l	%d4,%d1
	move.l	%d1,(%a2)		| AUDxLC
	move.w	WORDS(%a1),4(%a2)	| AUDxLEN
8:	move.l	PERIOD(%a1),%d1		| from 124 to 65535
	cmp.l	#124,%d1
	bcc.s	10f
	moveq	#124,%d1
10:	cmp.l	#65535,%d1
	bls.s	11f
	move.l	#65535,%d1
11:	move.w	%d1,6(%a2)		| AUDxPER
	clr.w	8(%a2)			| AUDxVOL
	bra.s	12f
9:	move.w	OUT(%a1),%d1		| the period and the volume of the field
	beq.s	13f
	move.w	%d1,6(%a2)
13:	move.w	OUT+2(%a1),8(%a2)
12:	lea	NOTE(%a1),%a1
	lea	16(%a2),%a2
	dbra	%d0,7b
	tst.w	%d3
	beq.s	.Ldone
	or.w	#0x8000,%d3
	move.w	%d3,0x96-0xA0-4*16(%a2)	| DMACON, from past the four channels: on
.Ldone:
	rts

| void hirahira_audio_write(void): Paula's registers from the game's loop, if the engine has
| changed anything; until the next field but one the interrupt leaves them to the game. While it
| writes, the interrupt leaves the engine alone (BUSY). The loop has stopped waiting for the blank
| (paula.rs, waiting).
	.globl	hirahira_audio_write
hirahira_audio_write:
	lea	hirahira_shared,%a0
	clr.b	WAITING(%a0)		| the loop no longer waits for the blank
	tst.b	ON(%a0)
	beq.s	3f
	movem.l	%d2-%d4/%a2,-(%sp)
	move.b	#1,BUSY(%a0)
	move.l	BLANKS(%a0),WRITTEN(%a0)
	tst.b	CHANGED(%a0)
	beq.s	2f
	lea	0xDFF000,%a2
	bsr	.Lregisters
2:	clr.b	BUSY(%a0)
	movem.l	(%sp)+,%d2-%d4/%a2
3:	rts

| u32 hirahira_notes(Note notes[4], const u8 *bank, u32 master): a field of the four notes, the
| same as Note::field in sound.rs: the envelope, the glide, the vibrato and the tremolo, as the
| period and the volume for Paula. Not 0 if Paula has something new to do: a period or a volume
| changed, a note struck, starting or ended (fields in sound.rs). On the stock A1200 an
| instruction read from Chip RAM costs about 20 cycles: the loop keeps in it only what most fields
| do, the decay or the hold and the volume, in 200 bytes, so that it stays in the 68020's 256 bytes
| of cache from the second note on; the attack, the release, the glide, the vibrato and the
| tremolo are after it. d2-d7/a2-a4 are saved; d0, d1, a0 and a1 are free.
	.section .text.hirahira_notes,"ax",@progbits
	.globl	hirahira_notes
hirahira_notes:
	movem.l	%d2-%d7/%a2-%a4,-(%sp)	| 9 registers: 36 bytes
	move.l	40(%sp),%a0		| the notes
	move.l	44(%sp),%a1		| the bank
	move.l	48(%sp),%d7		| the master volume
	lea	HIRAHIRA_SINE,%a2
	moveq	#3,%d6
	moveq	#0,%d0			| nothing new yet
.Lnote:
	move.l	OUT(%a0),%a3		| the period and the volume before
	tst.b	PRIORITY(%a0)
	beq	.Lended
	cmp.b	#3,DMA(%a0)		| the envelope only while the DMA is on
	bne.s	.Lperiod
	move.l	LEVEL(%a0),%d1
	move.b	STAGE(%a0),%d2
	bne.s	1f
	mulu.w	DECAY+2(%a0),%d1	| Decay: level * decay >> 16, both below 65 536
	clr.w	%d1
	swap	%d1
.Lsilent:
	move.l	%d1,LEVEL(%a0)		| Decay and Release end below volume 1
	cmp.l	#256,%d1
	bcc.s	.Lage
	clr.b	PRIORITY(%a0)
	bra.s	.Lage
1:	cmp.b	#2,%d2
	bne	.Lstages		| Attack and Release
	tst.l	COUNT(%a0)		| Hold: then the decay
	beq	.Lheld
	subq.l	#1,COUNT(%a0)
.Lage:
	addq.l	#1,AGE(%a0)
.Lperiod:
	move.l	AGE(%a0),%d1
	moveq	#6,%d2
	cmp.l	%d2,%d1
	bcs	.Lglide
	move.l	STEADY(%a0),%d1
.Lvibrato:
	tst.l	VIBRATO(%a0)
	bne	.Lswing
.Ltremolo:
	move.l	LEVEL(%a0),%d2
	tst.l	TREMOLO(%a0)
	bne	.Lbeat
.Lout:
	moveq	#0,%d3			| the volume, while the DMA starts or is on
	cmp.b	#2,DMA(%a0)
	bcs.s	2f
	mulu.w	%d7,%d2			| the level below 65 536, the master volume at most 4
	moveq	#10,%d3
	lsr.l	%d3,%d2
	moveq	#64,%d3
	cmp.l	%d3,%d2
	bcc.s	2f
	move.l	%d2,%d3
2:	moveq	#124,%d2		| the period, from 124 to 65535
	cmp.l	%d2,%d1
	bcc.s	3f
	move.l	%d2,%d1
3:	cmp.l	#65535,%d1
	bls.s	4f
	move.l	#65535,%d1
4:	move.w	%d1,OUT(%a0)
	move.w	%d3,OUT+2(%a0)
.Lcheck:
	move.b	DMA(%a0),%d1		| Off: only a new period or volume
	beq.s	5f
	cmp.b	#3,%d1			| Struck or Starting
	bne.s	6f
	tst.b	PRIORITY(%a0)		| On, and ended
	beq.s	6f
5:	cmp.l	OUT(%a0),%a3
	beq.s	.Lnext
6:	moveq	#1,%d0
.Lnext:
	lea	NOTE(%a0),%a0
	dbra	%d6,.Lnote
	movem.l	(%sp)+,%d2-%d7/%a2-%a4
	rts

| Out of the loop, what a note does only at some fields.
.Lended:
	clr.l	OUT(%a0)		| ended: (0, 0)
	bra	.Lcheck
.Lheld:
	clr.b	STAGE(%a0)		| the hold is over: the decay from the next field
	bra	.Lsilent
.Lstages:
	cmp.b	#3,%d2
	bne.s	1f
	sub.l	STEP(%a0),%d1		| Release: down by the step, not below 0
	bcc	.Lsilent
	moveq	#0,%d1
	bra	.Lsilent
1:	add.l	STEP(%a0),%d1		| Attack: up by the step, to the peak
	move.l	%d1,LEVEL(%a0)
	subq.l	#1,COUNT(%a0)
	bne	.Lage
	move.l	PEAK(%a0),LEVEL(%a0)
	move.b	#2,STAGE(%a0)
	move.l	HOLD(%a0),COUNT(%a0)
	bra	.Lage
.Lglide:
	move.l	INSTRUMENT(%a0),%a4	| the glide: period * 4096 / the word of this field
	add.l	%a1,%a4
	add.l	%d1,%d1
	moveq	#0,%d2
	move.w	18(%a4,%d1.l),%d2
	bne.s	1f
	moveq	#1,%d2
1:	move.l	PERIOD(%a0),%d1
	moveq	#12,%d3
	lsl.l	%d3,%d1
	divu.l	%d2,%d1
	bra	.Lvibrato
.Lswing:
	move.l	VIBRATO(%a0),%d2	| the vibrato: period * depth >> 16 * sine / 128
	move.w	VIBRATO+10(%a0),%d3	| the phase is below 65 536: its low word, and the step's,
	move.w	%d3,%d4			| added modulo 65 536
	add.w	VIBRATO+6(%a0),%d4
	move.w	%d4,VIBRATO+10(%a0)
	mulu.l	%d1,%d2
	clr.w	%d2
	swap	%d2
	rol.w	#5,%d3			| phase >> 11
	and.w	#31,%d3
	muls.l	0(%a2,%d3.w*4),%d2
	bpl.s	1f
	add.l	#127,%d2		| toward zero, as Rust divides
1:	asr.l	#7,%d2
	bmi.s	2f
	add.l	%d2,%d1			| saturating, as saturating_add_signed
	bcc	.Ltremolo
	moveq	#-1,%d1
	bra	.Ltremolo
2:	add.l	%d2,%d1
	bcs	.Ltremolo
	moveq	#0,%d1
	bra	.Ltremolo
.Lbeat:
	move.l	TREMOLO(%a0),%d3	| the tremolo: level * (65536 - depth * (127 + sine) >> 8) >> 16
	move.w	TREMOLO+10(%a0),%d4	| the phase, as the vibrato's
	move.w	%d4,%d5
	add.w	TREMOLO+6(%a0),%d5
	move.w	%d5,TREMOLO+10(%a0)
	rol.w	#5,%d4
	and.w	#31,%d4
	move.l	0(%a2,%d4.w*4),%d4
	moveq	#127,%d5
	add.l	%d5,%d4
	mulu.w	%d4,%d3			| the depth below 65 536, 127 + sine at most 254
	lsr.l	#8,%d3
	mulu.w	%d2,%d3			| level * (65536 - x) >> 16 is level - ceil(level * x / 65536),
	add.l	#65535,%d3		| with words only: x is at most 65 279
	clr.w	%d3
	swap	%d3
	sub.l	%d3,%d2
	bra	.Lout
