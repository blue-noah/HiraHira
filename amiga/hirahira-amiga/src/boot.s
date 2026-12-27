| The boot block of disk 1: what Commodore's for 2.0 and later does, and one mark for the timeline
| of the start (trace.rs), the EClock at which the machine begins to run our disk. Everything
| before it is Kickstart's.
|
| The mark is a public message port, "HiraHira.boot", 38 bytes that stay for the session: after
| the port, the low 32 bits of the EClock. Without timer.device or memory there is no mark.
|
| The system calls it with exec in a6 and an I/O request in a1; it answers with 0 in d0 and the
| address of dos.library's init in a0. Position-independent, copied out as raw bytes.

	.equ	FIND_RESIDENT, -96
	.equ	ALLOC_MEM, -198
	.equ	FIND_NAME, -276
	.equ	ADD_PORT, -354
	.equ	CLOSE_LIBRARY, -414
	.equ	OPEN_LIBRARY, -552
	.equ	READ_ECLOCK, -60
	.equ	DEVICE_LIST, 350
	.equ	RT_INIT, 22
	| ExpansionBase's flags, and the one that keeps the boot shell's window closed.
	.equ	EB_FLAGS, 34
	.equ	EBB_SILENTSTART, 6
	.equ	PORT, 34
	.equ	MARK_BYTES, PORT + 4 + 14
	.equ	MEMF_PUBLIC_CLEAR, 0x00010001

	.section .text.stub,"ax",@progbits
	.globl	_start
_start:
	movem.l	%d2/%a2-%a3,-(%sp)
	subq.l	#8,%sp
	lea	DEVICE_LIST(%a6),%a0
	lea	timer_name(%pc),%a1
	jsr	FIND_NAME(%a6)
	tst.l	%d0
	beq.s	.Lboot
	move.l	%a6,%a3
	move.l	%d0,%a6
	move.l	%sp,%a0
	jsr	READ_ECLOCK(%a6)
	move.l	%a3,%a6
	moveq	#MARK_BYTES,%d0
	move.l	#MEMF_PUBLIC_CLEAR,%d1
	jsr	ALLOC_MEM(%a6)
	tst.l	%d0
	beq.s	.Lboot
	move.l	%d0,%a1
	move.b	#4,8(%a1)		| NT_MSGPORT
	move.b	#2,14(%a1)		| PA_IGNORE
	move.l	4(%sp),PORT(%a1)
	lea	PORT+4(%a1),%a2
	move.l	%a2,10(%a1)
	lea	mark_name(%pc),%a0
1:	move.b	(%a0)+,(%a2)+
	bne.s	1b
	jsr	ADD_PORT(%a6)
.Lboot:
	addq.l	#8,%sp
	lea	expansion_name(%pc),%a1
	moveq	#37,%d0
	jsr	OPEN_LIBRARY(%a6)
	tst.l	%d0
	beq.s	2f
	move.l	%d0,%a1
	bset	#EBB_SILENTSTART,EB_FLAGS(%a1)
	jsr	CLOSE_LIBRARY(%a6)
2:	lea	dos_name(%pc),%a1
	jsr	FIND_RESIDENT(%a6)
	movem.l	(%sp)+,%d2/%a2-%a3
	tst.l	%d0
	beq.s	3f
	move.l	%d0,%a0
	move.l	RT_INIT(%a0),%a0
	moveq	#0,%d0
	rts
3:	moveq	#-1,%d0
	rts

timer_name:
	.asciz	"timer.device"
mark_name:
	.asciz	"HiraHira.boot"
expansion_name:
	.asciz	"expansion.library"
dos_name:
	.asciz	"dos.library"
	.balign	4
