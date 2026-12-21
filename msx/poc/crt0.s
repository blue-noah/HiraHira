; The start of the proof of concept: the cartridge header, the slot of page 2 and the C data.
;
; The ROM is an ASCII16 MegaROM. Bank 0, with this code, sits in page 1 (0x4000-0x7FFF) for all
; the run; the data banks are switched into page 2 (0x8000-0xBFFF) by writing to 0x7000. The BIOS
; calls INIT with page 1 already on our slot: we put page 2 on the same slot with ENASLT.

	.module crt0
	.globl	_main
	.globl	l__INITIALIZER
	.globl	s__INITIALIZER
	.globl	s__INITIALIZED
	.globl	l__DATA
	.globl	s__DATA

RSLREG	= 0x0138		; reads the primary slot register
ENASLT	= 0x0024		; puts a slot on a page
EXPTBL	= 0xFCC1		; for each primary slot: bit 7 if it is expanded
SLTTBL	= 0xFCC5		; for each primary slot: the secondary slot register

	.area	_HEADER (ABS)
	.org	0x4000
	.db	0x41, 0x42		; "AB": a cartridge
	.dw	init			; INIT
	.dw	0, 0, 0			; STATEMENT, DEVICE, TEXT
	.dw	0, 0, 0			; reserved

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
	ld	a, #1
	ld	(0x7000), a		; ASCII16: bank 1 in page 2
	call	gsinit
	jp	_main

	.area	_INITIALIZER
	.area	_GSINIT
gsinit:
	; The variables without a value start at zero: the RAM may hold anything.
	ld	bc, #l__DATA
	ld	a, b
	or	c
	jr	z, 1$
	ld	hl, #s__DATA
	ld	(hl), #0
	dec	bc
	ld	a, b
	or	c
	jr	z, 1$
	ld	de, #s__DATA + 1
	ldir
1$:	ld	bc, #l__INITIALIZER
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
	.area	_HEAP
