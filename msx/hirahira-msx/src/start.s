; The start of the Rust ROM: the cartridge header, the slot of page 2, the variables; then the
; ports and the BIOS calls that Rust asks for.
;
; The ROM is an ASCII16 MegaROM. The code fills bank 0, in page 1 (0x4000-0x7FFF), and bank 1, in
; page 2 (0x8000-0xBFFF). The BIOS calls INIT with page 1 already on our slot: we put page 2 on the
; same slot with ENASLT. What of the code does not fit goes on in the RAM of page 3, from 0xC000 to the
; variables: the ROM has it in the bank RAM_BANK, and it is copied at the start. The bank FAR_BANK is
; the far code, which seldom runs: far_call puts it in page 2 for the time of a call (tools/place.py
; chooses what is there). The data are between the code and those two banks, and after them there are
; 128 KB for what the cartridge keeps (ADR 0048).
;
; The signature says that the ROM can use an ASCII16-X, a cartridge with the same registers and a flash
; that the game can write: emulators choose that mapper by it. On an ASCII16 it is only eight bytes.
;
; Rust's extern "C" is SDCC's __sdcccall(1): the first 8-bit argument in A, the second in L, an
; 8-bit result in A; IX is kept.

	.module start
	.globl	_main
	.globl	l__INITIALIZER
	.globl	s__INITIALIZER
	.globl	s__INITIALIZED
	.globl	l__BSS
	.globl	s__BSS

RSLREG	= 0x0138		; reads the primary slot register
ENASLT	= 0x0024		; puts a slot on a page
CHGMOD	= 0x005F		; changes the screen mode
CHPUT	= 0x00A2		; writes a character
RAM_BANK = 54			; as in the Makefile
FAR_BANK = 55
EXPTBL	= 0xFCC1		; for each primary slot: bit 7 if it is expanded
SLTTBL	= 0xFCC5		; for each primary slot: the secondary slot register

	.area	_HEADER (ABS)
	.org	0x4000
	.db	0x41, 0x42		; "AB": a cartridge
	.dw	init			; INIT
	.dw	0, 0, 0			; STATEMENT, DEVICE, TEXT
	.dw	0, 0, 0			; reserved
	.ascii	"ASCII16X"

	.area	_HOME
	.area	_CODE
init:
	di
	ld	sp, #0xF380		; below the BIOS variables
	; The slot ID of page 1: bit 7 expanded, bits 3-2 secondary, bits 1-0 primary.
	call	RSLREG
	rrca
	rrca
	and	#0x03
	ld	c, a
	ld	b, #0
	ld	hl, #EXPTBL
	add	hl, bc
	ld	a, (hl)
	and	#0x80
	or	c
	ld	c, a
	jp	p, 1$			; not expanded: the primary slot is enough
	inc	hl
	inc	hl
	inc	hl
	inc	hl			; SLTTBL + primary slot
	ld	a, (hl)
	and	#0x0C			; the secondary slot of page 1
	or	c
	ld	c, a
1$:	ld	a, c
	ld	h, #0x80
	call	ENASLT			; page 2 on our slot
	ld	bc, #s__BSS - 0xC000	; the code in RAM, up to the variables
	ld	a, b
	or	c
	jr	z, 2$
	ld	a, #RAM_BANK
	ld	(0x7000), a		; ASCII16: its bank in page 2
	ld	hl, #0x8000
	ld	de, #0xC000
	ldir
2$:	ld	a, #1
	ld	(0x7000), a		; ASCII16: bank 1 in page 2
	call	gsinit
	ld	a, #1
	ld	(code_bank), a
	jp	_main

; void far_call(void (*routine)(void *), void *argument): a routine of the far bank. It is called from
; the code of pages 1 and 2, never from the far one.
_far_call::
	ld	a, #FAR_BANK
	call	2$
	ex	de, hl			; the argument in HL
	call	1$
	ld	a, #1
	jr	2$
1$:	push	de
	ret
2$:	ld	(code_bank), a
	ld	(0x7000), a
	ret

; void mark(uint8_t what): does nothing, openMSX's script stops here to read the time.
_mark::
	ret

; void port_out(uint8_t port, uint8_t value)
_port_out::
	ld	c, a
	out	(c), l
	ret

; uint8_t port_in(uint8_t port)
_port_in::
	ld	c, a
	in	a, (c)
	ret

; void text_screen(void): SCREEN 0. The BIOS may turn the interrupts on.
_text_screen::
	push	ix
	xor	a
	call	CHGMOD
	di
	pop	ix
	ret

; void text_put(uint8_t character)
_text_put::
	push	ix
	call	CHPUT
	di
	pop	ix
	ret

	.area	_INITIALIZER
	.area	_GSINIT
gsinit:
	; The variables without a value start at zero: the RAM may hold anything.
	ld	bc, #l__BSS		; Rust's zeroed statics (elf2rel puts .bss in _BSS)
	ld	a, b
	or	c
	jr	z, 3$
	ld	hl, #s__BSS
	ld	(hl), #0
	dec	bc
	ld	a, b
	or	c
	jr	z, 3$
	ld	de, #s__BSS + 1
	ldir
3$:	ld	bc, #l__INITIALIZER
	ld	a, b
	or	c
	jr	z, 2$
	ld	de, #s__INITIALIZED
	ld	hl, #s__INITIALIZER
	ldir
2$:
	.area	_GSFINAL
	ret

	.area	_DATA
	.area	_INITIALIZED
	.area	_BSEG
	.area	_BSS
code_bank::			; the bank of the code in page 2
	.ds	1
	.area	_HEAP
