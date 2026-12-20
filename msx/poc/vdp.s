; The work that C cannot do fast enough: VRAM transfers and the petals' step.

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

; void petals_move(void): moves the eight petals one frame and writes their sprite attributes in
; `attributes`. A petal is 5 bytes: y in 8.8 fixed point, x, speed, phase (struct petal in C).
_petals_move::
	push	ix
	ld	ix, #_petals
	ld	hl, #_attributes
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
	ld	(hl), a
	inc	hl
	ld	a, 4 (ix)		; x + sway[(phase >> 1) & 31]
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
	ld	a, 4 (ix)		; the pattern: ((phase >> 3) & 7) * 4
	rrca
	and	a, #0x1C
	ld	(hl), a
	inc	hl
	ld	(hl), #0
	inc	hl
	ld	de, #5
	add	ix, de
	djnz	1$
	pop	ix
	ret

; void mark(uint8_t what): a = what. Does nothing: openMSX's script stops here to read the time.
_mark::
	ret
