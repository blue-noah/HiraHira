; What the game needs in assembler: the transfers to the V9968, the keyboard, the joystick and the
; frame. Linked right after start.s, so that it is in page 1: rom_out changes the bank of page 2.
;
; Whoever talks to the VDP or the keyboard does it with the interrupts off, because the BIOS's
; handler does too, and turns them on again; rom_source turns them off and rom_out on, for the whole
; transfer.

	.module game
	.globl	_VDP_PORT		; the V9968's first port (vdp.rs)
	.globl	_HIDDEN_TABLE
	.globl	_SPRITES_AT		; where the next sprites go (vdp.rs)
	.globl	code_bank
	.area	_BSS
rom_bank::
	.ds	1
rom_port:
	.ds	1

	.area	_CODE

; void rom_source(uint8_t bank, uint8_t port)
_rom_source::
	di
	ld	(rom_bank), a
	ld	a, l
	ld	(rom_port), a
	ret

; Writes B bytes, or 256, from HL to port C: a multiple of 16. OTIR takes 23 T-states a byte, sixteen OUTI in a
; row 19; the V9938 and the V9958 need 15.
	.macro	out16	?again
again:
	.rept	16
	outi
	.endm
	jp	nz, again
	.endm

; void rom_out(uint16_t address, uint16_t length): from the ROM's bank to the port. The address is
; a multiple of 256, so a bank ends at the end of a block, or all is in one bank.
_rom_out::
	ld	a, (rom_bank)
	ld	(0x7000), a
	ld	a, (rom_port)
	ld	c, a
1$:	ld	a, d
	or	a
	jr	z, 2$
	ld	b, #0
	out16
	dec	d
	ld	a, h
	cp	#0xC0
	jr	nz, 1$
	ld	h, #0x80
	ld	a, (rom_bank)
	inc	a
	ld	(rom_bank), a
	ld	(0x7000), a
	jr	1$
2$:	ld	a, e
	or	a
	jr	z, 3$
	ld	b, a
	otir
3$:	ld	a, (code_bank)
	ld	(0x7000), a
	ei
	ret

; void command(const uint8_t *registers): waits for the command engine, then R#32 to R#46.
_command::
	ld	a, (_VDP_PORT)
	inc	a
	ld	c, a			; the control port
	di
	ld	a, #2			; S#2, bit 0: a command is running
	out	(c), a
	ld	a, #0x80 + 15
	out	(c), a
1$:	in	a, (c)
	rrca
	jr	c, 1$
	xor	a			; S#0 for the BIOS
	out	(c), a
	ld	a, #0x80 + 15
	out	(c), a
	ld	a, #32			; R#17: from R#32, one after the other
	out	(c), a
	ld	a, #0x80 + 17
	out	(c), a
	inc	c
	inc	c			; the registers' port
	ld	b, #15
	otir
	ei
	ret

; void sprites_out(const uint8_t *attributes, uint16_t length): to the hidden table, 0xFA00 or 0xFE00, from
; its byte SPRITES_AT.
_sprites_out::
	ld	a, (_VDP_PORT)
	inc	a
	ld	c, a			; the control port
	di
	ld	a, #3
	out	(c), a
	ld	a, #0x80 + 14
	out	(c), a
	ld	a, (_SPRITES_AT)
	out	(c), a
	ld	a, (_HIDDEN_TABLE)
	out	(c), a
	dec	c			; the VRAM's port
	ld	a, e
	and	a, #0x0F
	jr	z, 1$
	ld	b, a			; first the bytes over a multiple of 16
	otir
1$:	ld	a, e
	and	a, #0xF0
	jr	z, 2$
	ld	b, a			; then those over a multiple of 256
	out16
2$:	ld	a, d
	or	a
	jr	z, 4$
3$:	ld	b, #0
	out16
	dec	d
	jr	nz, 3$
4$:	ei
	ret

; uint8_t key_row(uint8_t row)
_key_row::
	ld	c, a
	di
	in	a, (0xAA)
	and	a, #0xF0
	or	a, c
	out	(0xAA), a
	in	a, (0xA9)
	ei
	ret

; uint8_t joystick(void): port 1, from the PSG's register 14, chosen by bit 6 of register 15. openMSX's
; script stops at _contacts and may change A.
_joystick::
	di
	ld	a, #15
	out	(0xA0), a
	in	a, (0xA2)
	and	a, #0xBF
	or	a, #0x03		; the buttons' pins high, to read them
	out	(0xA1), a
	ld	a, #14
	out	(0xA0), a
	in	a, (0xA2)
_contacts::
	ei
	ret

; uint8_t pressed(uint8_t buttons): openMSX's script stops here and may change A.
_pressed::
	ret

; void halt(void)
_halt::
	ei
	halt
	ret
