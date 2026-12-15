/* L'eseguibile del gioco. Il gioco si compila con il modello di codice "large": ogni dato si
   indirizza con un indirizzo assoluto a 32 bit, che AmigaDOS riloca al caricamento, e non con un
   offset a 16 bit dal PC come nel modello "small" della prova di Rust. Così codice, dati, bss e
   asset possono stare in hunk separati, e il codice può superare i 32 KB. _start va per primo,
   perché AmigaDOS comincia dal primo byte del primo hunk. */
SECTIONS {
  .text : { *(.text._start) *(.text .text.*) *(.rodata .rodata.*) }
  .data : { *(.data .data.*) }
  .bss : { *(.bss .bss.*) *(COMMON) }
  .assets : { *(.assets) }
  /DISCARD/ : { *(.comment) *(.note*) *(.llvmbc) *(.llvmcmd) }
}
