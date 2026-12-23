; What the sounds need in assembler: the calls of the BIOS with its registers, the bank of page 2,
; and the PSG with the interrupts off. Linked after game.s, in page 1: rom_read changes page 2.

	.module sound
	.globl	rom_bank
	.globl	code_bank

RDSLT	= 0x000C		; reads a byte of a slot
WRSLT	= 0x0014		; writes it

	.area	_CODE

; void rom_read(uint16_t address, uint8_t *to): 32 bytes of the ROM, from the bank of rom_source.
_rom_read::
	di
	ld	a, (rom_bank)
	ld	(0x7000), a
	ld	bc, #32
	ldir
	ld	a, (code_bank)
	ld	(0x7000), a
	ei
	ret

; uint8_t slot_read(uint8_t slot, uint16_t address)
_slot_read::
	ex	de, hl
	push	ix
	call	RDSLT
	pop	ix
	ei
	ret

; void opll_enable(uint8_t slot): the ports of an OPLL on a cartridge, bit 0 of its 0x7FF6.
_opll_enable::
	ld	hl, #0x7FF6
	push	ix
	push	af
	call	RDSLT
	or	a, #1
	ld	e, a
	pop	af
	ld	hl, #0x7FF6
	call	WRSLT
	pop	ix
	ei
	ret

; void psg_out(uint8_t register, uint8_t value): the BIOS's interrupt chooses a register too.
_psg_out::
	di
	out	(0xA0), a
	ld	a, l
	out	(0xA1), a
	ei
	ret
