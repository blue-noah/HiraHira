; The painting of hello.c, prepared by tools/background.py. It sits in an ordinary data section,
; so in Fast RAM if there is any: the program copies it into a Chip RAM BitMap.

	section	data,data

	xdef	_garden
_garden:
	incbin	"garden-spring.bin"
