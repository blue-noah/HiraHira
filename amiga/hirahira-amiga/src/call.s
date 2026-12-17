| HiraHira per Amiga: l'ingresso del programma e la chiamata alle librerie di AmigaOS.
|
| Si assembla con GNU as per m68k (binutils-m68k-linux-gnu, nell'immagine della toolchain Rust) e
| si collega con gli oggetti di rustc. Poche funzioni, perché il resto sta in Rust:
|
| - _start: AmigaDOS chiama il programma con gli argomenti in a0 e la loro lunghezza in d0; li
|   passa a hirahira_main come una funzione C, sulla pila;
| - amiga_call: chiama una funzione di libreria con la base in a6 e i registri presi da una
|   struttura Regs (d0-d7, a0-a5). Restituisce d0, e scrive d0 e d1 nella struttura.
| - hirahira_call4: lo stesso per le funzioni che prendono solo d0, d1, a0 e a1, senza struttura.
| - memcpy, memset e memcmp: prendono il posto di quelle deboli di compiler_builtins, e vanno a
|   long.

	.section .text._start,"ax",@progbits
	.globl	_start
_start:
	move.l	%d0,-(%sp)		| lunghezza degli argomenti
	move.l	%a0,-(%sp)		| argomenti
	jsr	hirahira_main
	addq.l	#8,%sp
	rts

| u32 amiga_call(Regs *regs, void *base, i32 offset)
	.section .text.amiga_call,"ax",@progbits
	.globl	amiga_call
amiga_call:
	movem.l	%d2-%d7/%a2-%a6,-(%sp)	| 11 registri: 44 byte
	move.l	48(%sp),%a0		| regs
	move.l	52(%sp),%a6		| la base della libreria
	move.l	56(%sp),%d0		| l'offset LVO, negativo
	move.l	%a0,-(%sp)		| regs, per scriverci il risultato
	lea	1f(%pc),%a1
	move.l	%a1,-(%sp)		| dove torna la funzione
	lea	0(%a6,%d0.l),%a1
	move.l	%a1,-(%sp)		| la funzione
	movem.l	(%a0),%d0-%d7/%a0-%a5
	rts				| salta alla funzione, che tornerà a 1:
1:	move.l	(%sp)+,%a1		| regs
	move.l	%d0,(%a1)
	move.l	%d1,4(%a1)
	movem.l	(%sp)+,%d2-%d7/%a2-%a6
	rts

| u32 hirahira_call4(void *base, i32 offset, u32 d0, u32 d1, u32 a0, u32 a1): una funzione di
| libreria che prende al più d0, d1, a0 e a1, quelli che una funzione C può sporcare. Senza la
| struttura Regs azzerata, i quattordici registri caricati e gli undici salvati di amiga_call: le
| chiamate di ogni giro (WaitTOF, QBlit, SetSignal, Wait, Forbid...) costavano 50 µs l'una
| sull'A1200 di serie.
	.section .text.hirahira_call4,"ax",@progbits
	.globl	hirahira_call4
hirahira_call4:
	move.l	%a6,-(%sp)
	move.l	8(%sp),%a6		| la base
	move.l	12(%sp),%d0		| l'offset LVO, negativo
	pea	1f(%pc)			| dove torna la funzione
	pea	0(%a6,%d0.l)		| la funzione
	movem.l	24(%sp),%d0-%d1/%a0-%a1	| gli argomenti, dopo a6 e i due indirizzi
	rts				| salta alla funzione, che tornerà a 1:
1:	move.l	(%sp)+,%a6
	rts

| u32 hirahira_read_eclock(void *base, u32 value[2]): ReadEClock di timer.device, con il solo a0.
| Con amiga_call costava una struttura Regs azzerata e quattordici registri caricati: sull'A1200
| di serie quasi 60 µs, e il giro lo legge una dozzina di volte.
	.section .text.hirahira_read_eclock,"ax",@progbits
	.globl	hirahira_read_eclock
hirahira_read_eclock:
	move.l	%a6,-(%sp)
	move.l	8(%sp),%a6		| la base del device
	move.l	12(%sp),%a0		| l'EClockVal
	jsr	-60(%a6)
	move.l	(%sp)+,%a6
	rts

| Il c2p, da chunky a piani, come planar::convert in Rust: 16 pixel, un byte l'uno, letti come
| quattro parole lunghe, diventano una parola per piano. Il backend m68k di LLVM tiene le costanti
| degli scorrimenti sulla pila e ne ricarica i valori a ogni giro; qui stanno tutte nei registri:
| a, b, c, d in d0-d3, d4 di lavoro, le maschere in d5 e d6, lo scorrimento di 14 in d7.

| Scambia dentro \x i bit della maschera \mask con quelli \shift posti più in alto.
	.macro	delta x, mask, shift
	move.l	\x,%d4
	lsr.l	\shift,%d4
	eor.l	\x,%d4
	and.l	\mask,%d4
	eor.l	%d4,\x
	lsl.l	\shift,%d4
	eor.l	%d4,\x
	.endm

| Scambia i bit della maschera \mask di \low con quelli \shift posti più in alto di \high.
	.macro	merge high, low, mask, shift
	move.l	\high,%d4
	lsr.l	\shift,%d4
	eor.l	\low,%d4
	and.l	\mask,%d4
	eor.l	%d4,\low
	lsl.l	\shift,%d4
	eor.l	%d4,\high
	.endm

| I 16 pixel da (a0)+ nelle quattro parole lunghe, convertiti: il piano k in d3 basso, d1 basso,
| d3 alto, d1 alto, d2 basso, d0 basso, d2 alto, d0 alto, per k da 0 a 7.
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

| void hirahira_c2p16(const u8 *pixels, u16 *planes): le 8 parole, una per piano.
	.section .text.hirahira_c2p16,"ax",@progbits
	.globl	hirahira_c2p16
hirahira_c2p16:
	movem.l	%d2-%d7,-(%sp)		| 6 registri: 24 byte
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

| void hirahira_c2p_row(const u8 *pixels, u32 groups, u16 *const planes[6]): `groups` gruppi di 16
| pixel di fila, scritti una parola dopo l'altra nei 6 piani, dagli indirizzi in `planes`.
	.section .text.hirahira_c2p_row,"ax",@progbits
	.globl	hirahira_c2p_row
hirahira_c2p_row:
	movem.l	%d2-%d7/%a2-%a6,-(%sp)	| 11 registri: 44 byte
	move.l	48(%sp),%a0		| pixels
	move.l	52(%sp),%d0		| groups
	move.l	56(%sp),%a6		| planes
	move.l	%d0,-(%sp)		| il contatore, sulla pila: i registri servono tutti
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

| La coda dei blit, per QBlit di graphics.library. Il nodo è una struct bltnode (18 byte) seguita
| da quattro parole lunghe nostre: il prossimo blit, la fine dei blit, il task e i suoi segnali
| (blits.rs). Il sistema chiama la funzione con a0 = $DFF000 e a1 = il nodo,
| quando il blitter è libero, e di nuovo alla fine di ogni blit finché torna diversa da zero;
| poi chiama la pulizia. Tutte e due girano nell'interrupt del blitter: possono cambiare solo
| d0, d1, a0 e a1.

| Scrive i registri del prossimo blit, nell'ordine di blitter::Blit, e lo fa partire con
| BLTSIZH. Torna diversa da zero se dopo questo ce ne sono altri.
	.section .text.hirahira_blit_next,"ax",@progbits
	.globl	hirahira_blit_next
hirahira_blit_next:
	move.l	%a2,-(%sp)
	move.l	18(%a1),%a2		| il prossimo blit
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
	move.w	(%a2)+,0x5E(%a0)	| BLTSIZH: parte
	move.l	%a2,18(%a1)
	moveq	#0,%d0
	cmp.l	22(%a1),%a2
	beq.s	1f
	moveq	#1,%d0
1:	move.l	(%sp)+,%a2
	tst.l	%d0
	rts

| Alla fine dell'ultimo blit: Signal(task, segnali) al task che aspetta.
	.section .text.hirahira_blit_done,"ax",@progbits
	.globl	hirahira_blit_done
hirahira_blit_done:
	move.l	%a6,-(%sp)
	move.l	30(%a1),%d0		| i segnali
	move.l	26(%a1),%a1		| il task
	move.l	4.w,%a6
	jsr	-324(%a6)		| Signal
	move.l	(%sp)+,%a6
	rts

| u32 hirahira_unpack(State *state): il decodificatore LZ degli asset (unpack.rs), le stesse cose
| di Decoder::step. Decodifica sequenze intere finché il flusso finisce o la prossima non sta
| nell'uscita. State, a parole lunghe: il flusso e la sua fine, l'uscita, il suo inizio e la sua
| fine, l'ultima distanza, il nibble basso rimasto (-1 se non c'è). Torna 0 se la prossima
| sequenza non ci sta, e allora lo stato è quello di prima di lei; 1 alla fine del flusso; 2 se
| il flusso è rotto. Sull'A1200 di serie il codice sta in Chip RAM: i giri della copia stanno
| nella cache delle istruzioni del 68020, e tutto il resto in poco più di 300 byte.
|
| Registri: a0 il flusso, a1 l'uscita, a2 da dove si copia, a3 l'inizio dell'uscita, a4 la sua
| fine, a5 la fine del flusso, a6 lo stato; d0 il token, d1 i letterali e la lunghezza, d2 la
| distanza, d3 il nibble rimasto, d4 la distanza nuova; d5, d6 e d7 il flusso, l'uscita e il
| nibble all'inizio della sequenza.

| Il prossimo nibble in \reg: quello rimasto, o la metà alta di un byte nuovo.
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

| d1, la base, più un nibble; se il nibble è 15, più 15 e un byte; se il byte è 255, una parola
| al posto di tutto. Usa d4.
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
	movem.l	%d2-%d7/%a2-%a6,-(%sp)	| 11 registri: 44 byte
	move.l	48(%sp),%a6		| lo stato
	move.l	(%a6),%a0
	move.l	4(%a6),%a5
	move.l	8(%a6),%a1
	move.l	12(%a6),%a3
	move.l	16(%a6),%a4
	move.l	20(%a6),%d2
	move.l	24(%a6),%d3
.Lsequence:
	cmp.l	%a5,%a0
	bcc	.Lbroken		| il flusso finisce prima della fine
	move.l	%a0,%d5
	move.l	%a1,%d6
	move.l	%d3,%d7
	moveq	#0,%d0
	move.b	(%a0)+,%d0		| il token: OOO LL MMM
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
	beq	.Lend			| la parola 0: la fine
	cmp.l	#1,%d1
	beq	.Lsequence		| la parola 1: niente copia
.Lkind:
	lsr.w	#5,%d0			| il tipo di distanza, OOO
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
	moveq	#0,%d4			| 110: parola + 1
	move.b	(%a0)+,%d4
	lsl.w	#8,%d4
	move.b	(%a0)+,%d4
	addq.l	#1,%d4
	bra.s	.Lcopy
.Lrepeat:				| 111: la distanza di prima, se c'è
	move.l	%d2,%d4
	beq.s	.Lbroken
.Lcopy:
	move.l	%a1,%a2
	sub.l	%d4,%a2
	cmp.l	%a3,%a2
	bcs.s	.Lbroken		| da prima dell'inizio dell'uscita
	move.l	%a1,%d0
	add.l	%d1,%d0
	cmp.l	%a4,%d0
	bhi.s	.Lfull
	move.l	%d4,%d2
	subq.l	#1,%d1
.Lcopy_bytes:				| in avanti, un byte alla volta: ripete se si sovrappone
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
| Al posto di quella di compiler_builtins, che è debole: su m68k un u32 è allineato a 2, e lei
| copiava quasi sempre a byte o a parole spostate. Il 68020 legge e scrive long a ogni indirizzo:
| si allinea la destinazione a 4, poi 16 byte per giro, poi i byte che restano.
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
	lsr.l	#4,%d0			| giri da 16 byte
	andi.w	#15,%d1			| i byte che restano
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
	dbra	%d1,.Lmemcpy_byte		| qui n è sotto 16
	move.l	4(%sp),%d0
	rts

| int memcmp(const void *a, const void *b, usize n), e bcmp, che basta uguale o no
|
| Al posto di quelle di compiler_builtins, deboli anche loro: confrontavano a byte con quattordici
| istruzioni l'uno, e il disegno confronta così il campo del core, 78 byte, a ogni fotogramma.
| Qui quattro byte per confronto, poi i byte che restano; dove un long è diverso, i suoi byte
| dicono quale viene prima. Senza CMPM: con CMPM l'emulazione di Copperline si fermava a metà
| partita.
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
	addq.l	#4,%d1			| i byte che restano, da 0 a 3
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
| Come memcpy: la destinazione allineata a 4, poi long con il byte ripetuto quattro volte.
	.section .text.memset,"ax",@progbits
	.globl	memset
memset:
	move.l	%d2,-(%sp)
	move.l	8(%sp),%a1		| dst
	move.l	12(%sp),%d0		| c, solo il byte basso
	move.l	16(%sp),%d1		| n
	cmpi.l	#16,%d1
	bcs.s	.Lmemset_bytes
	andi.l	#0xff,%d0
	mulu.l	#0x01010101,%d0		| il byte in tutti e quattro
.Lmemset_align:
	move.w	%a1,%d2
	andi.w	#3,%d2
	beq.s	.Lmemset_long
	move.b	%d0,(%a1)+
	subq.l	#1,%d1
	bra.s	.Lmemset_align
.Lmemset_long:
	move.l	%d1,%d2
	lsr.l	#4,%d2			| giri da 16 byte
	andi.w	#15,%d1			| i byte che restano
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
	dbra	%d1,.Lmemset_byte		| qui n è sotto 16
	move.l	(%sp)+,%d2
	move.l	4(%sp),%d0
	rts
