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
