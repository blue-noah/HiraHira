/* Il codice e le costanti in una sezione sola: il backend m68k di LLVM indirizza .rodata con
   offset relativi al PC a 16 bit, che nel formato Hunk non possono passare da un hunk all'altro.
   _start per primo, perché AmigaDOS comincia dal primo byte del primo hunk. */
SECTIONS {
  .text : { *(.text._start) *(.text .text.*) *(.rodata .rodata.*) }
  .data : { *(.data .data.*) }
  .bss  : { *(.bss .bss.*) *(COMMON) }
  /DISCARD/ : { *(.comment) *(.note*) *(.llvmbc) *(.llvmcmd) }
}
