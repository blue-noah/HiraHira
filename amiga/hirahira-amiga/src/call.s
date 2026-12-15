| HiraHira per Amiga: l'ingresso del programma e la chiamata alle librerie di AmigaOS.
|
| Si assembla con GNU as per m68k (binutils-m68k-linux-gnu, nell'immagine della toolchain Rust) e
| si collega con gli oggetti di rustc. Due funzioni sole, perché il resto sta in Rust:
|
| - _start: AmigaDOS chiama il programma con gli argomenti in a0 e la loro lunghezza in d0; li
|   passa a hirahira_main come una funzione C, sulla pila;
| - amiga_call: chiama una funzione di libreria con la base in a6 e i registri presi da una
|   struttura Regs (d0-d7, a0-a5). Restituisce d0, e scrive d0 e d1 nella struttura.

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
