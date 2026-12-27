; The flash of an ASCII16-X cartridge (ADR 0047): whether the ROM is in one, and what writes there.
; Linked in page 1: both routines change page 2.
;
; While the flash works, any read of the cartridge gets its status and not its bytes: what gives the
; commands and waits runs in the RAM, with the interrupts off, because their handler is in the ROM. No other
; language can do it: the code must copy itself, and touch nothing of the ROM until the flash is ready.

	.module flash
	.globl	code_bank
	.area	_CODE

; uint8_t flash_found(void): 1 if the bank register of page 2 answers at 0xB000 too, as on the ASCII16-X
; alone. No command for the flash, and on an ASCII16 the write does nothing; if there is RAM instead, it
; gets its byte back.
_flash_found::
	di
	ld	hl, #0xB000
	ld	c, (hl)
	ld	(hl), #0		; bank 0 in page 2, where page 1 has it
	ld	de, #0x4010		; the signature
	ld	hl, #0x8010
	ld	b, #8
1$:	ld	a, (de)
	cp	a, (hl)
	jr	nz, 2$
	inc	de
	inc	hl
	djnz	1$
	ld	c, #1
	jr	3$
2$:	ld	a, c
	ld	(0xB000), a
	ld	c, #0
3$:	ld	a, (code_bank)
	ld	(0x7000), a
	ld	a, c
	ei
	ret

; uint8_t flash_run(const struct { uint8_t bank, erases; uint16_t to; const uint8_t *from; } *job): in `bank`
; erases the sector, or writes the 256 bytes at `from`, in the RAM, to `to`, which is under 0xA000: above it
; there are the bank registers. 1 if the flash has done it in time.
_flash_run::
	push	ix
	push	hl
	pop	ix
	ld	hl, #begin - end
	add	hl, sp
	ld	sp, hl
	push	hl			; where the routine goes, below the stack
	ex	de, hl
	ld	hl, #begin
	ld	bc, #end - begin
	di
	ldir
	pop	hl
	call	1$
	ld	e, a
	ld	hl, #end - begin
	add	hl, sp
	ld	sp, hl
	ld	a, (code_bank)
	ld	(0x7000), a
	ld	a, e
	pop	ix
	ei
	ret
1$:	jp	(hl)

; It has only relative jumps.
begin:
	ld	a, 0 (ix)
	ld	(0x7000), a
	ld	a, 1 (ix)
	or	a
	jr	z, 3$
	; Erase the sector: 0.3 s as a rule, 1 s at most. The wait is of three or more, at 3.58 MHz.
	ld	hl, #0x8AAA
	ld	de, #0x8555
	ld	a, #0x55
	ld	(hl), #0xAA
	ld	(de), a
	ld	(hl), #0x80
	ld	(hl), #0xAA
	ld	(de), a
	ld	hl, #0x8000
	ld	(hl), #0x30
	ld	d, #5
	ld	bc, #0
1$:	ld	a, (hl)
	inc	a
	jr	z, 7$			; 0xFF: erased
	dec	bc
	ld	a, b
	or	a, c
	jr	nz, 1$
	dec	d
	jr	nz, 1$
	jr	6$
	; Write the bytes, 0.1 ms each as a rule, 1.2 ms at most. A blank one is there already.
3$:	ld	e, 2 (ix)
	ld	d, 3 (ix)
	ld	l, 4 (ix)
	ld	h, 5 (ix)
	ld	b, #0
4$:	ld	c, (hl)
	ld	a, c
	inc	a
	jr	z, 5$
	ld	a, #0xAA
	ld	(0x8AAA), a
	ld	a, #0x55
	ld	(0x8555), a
	ld	a, #0xA0
	ld	(0x8AAA), a
	ld	a, c
	ld	(de), a
	push	bc
	ld	b, #0
2$:	ld	a, (de)
	cp	a, c
	jr	z, 8$
	ex	(sp), hl		; time: 256 turns are 5 ms
	ex	(sp), hl
	djnz	2$
	pop	bc
6$:	ld	a, #0xF0		; the flash reads again
	ld	(0x8000), a
	xor	a, a
	ret
8$:	pop	bc
5$:	inc	hl
	inc	de
	djnz	4$
7$:	ld	a, #1
	ret
end:
