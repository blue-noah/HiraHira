; Il dipinto di hello.c, preparato da tools/background.py. Sta in una sezione dati qualsiasi,
; quindi in Fast RAM se c'è: il programma lo copia in una BitMap di Chip RAM.

	section	data,data

	xdef	_garden
_garden:
	incbin	"garden-spring.bin"
