; The work that C cannot do fast enough, VRAM transfers and the petals' step, and the BIOS calls.

	.module vdp
	.globl	_petals
	.globl	_attributes
	.globl	_sway
	.area	_CODE

; void vram_write(const uint8_t *source, uint16_t length): hl = source, de = length.
; The address is set beforehand (vram_at in C). OTIR writes a byte every 23 T-states: the
; V9938 and the V9958 need 15 in the bitmap screens, even with the screen on and sprites shown
; (map.grauw.nl/articles/vdp_tut.php); openMSX checks it in `make check`.
_vram_write::
	ld	c, #0x98
	ld	a, e
	or	a
	jr	z, 2$
	ld	b, e
	otir
2$:	ld	a, d
	or	a
	ret	z
3$:	ld	b, #0
	otir
	dec	d
	jr	nz, 3$
	ret

; void petals_move(uint8_t tile): a = the sheet's tile of the petal's first turn. Moves the eight
; petals one frame and writes their sprite attributes of mode 3 in `attributes`, after the pair's
; two: Y and its high bits, X and the tile; the other bytes are set once in C. A petal is 5 bytes:
; y in 8.8 fixed point, x, speed, phase (struct petal in C).
_petals_move::
	push	ix
	ld	c, a
	ld	ix, #_petals
	ld	hl, #_attributes + 16
	ld	b, #8
1$:	inc	4 (ix)			; the phase
	ld	a, 0 (ix)		; y += speed
	add	a, 3 (ix)
	ld	0 (ix), a
	ld	a, 1 (ix)
	adc	a, #0
	cp	#228			; past the bottom (212 + 16): back to the top, further right
	jr	c, 2$
	ld	a, 2 (ix)
	add	a, #83
	ld	2 (ix), a
	xor	a
	ld	0 (ix), a
2$:	ld	1 (ix), a
	sub	a, #17			; the sprite shows one line below its Y
	ld	(hl), a			; +0: Y
	inc	hl
	sbc	a, a			; above the top Y is negative: its high bits are 1
	and	a, #3
	ld	(hl), a			; +1: Y's high bits, size 16
	inc	hl
	inc	hl
	inc	hl
	ld	a, 4 (ix)		; +4: x + sway[(phase >> 1) & 31]
	rrca
	and	a, #31
	ld	e, a
	ld	d, #0
	push	hl
	ld	hl, #_sway
	add	hl, de
	ld	a, (hl)
	pop	hl
	add	a, 2 (ix)
	ld	(hl), a
	inc	hl
	inc	hl
	inc	hl
	ld	a, 4 (ix)		; +7: the tile, the first turn's + ((phase >> 3) & 7)
	rrca
	rrca
	rrca
	and	a, #7
	add	a, c
	ld	(hl), a
	inc	hl
	ld	de, #5
	add	ix, de
	djnz	1$
	pop	ix
	ret

; void message(const char *text): hl = text. SCREEN 0 by the BIOS, the text, and the end.
_message::
	push	hl
	xor	a
	call	0x005F			; CHGMOD
	pop	hl
1$:	ld	a, (hl)
	or	a
	jr	z, 2$
	push	hl
	call	0x00A2			; CHPUT
	pop	hl
	inc	hl
	jr	1$
2$:	di
	halt

; void mark(uint8_t what): a = what. Does nothing: openMSX's script stops here to read the time.
_mark::
	ret
