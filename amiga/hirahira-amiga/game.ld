/* The game executable. The game is compiled with the "large" code model: every datum is
   addressed with an absolute 32-bit address, which AmigaDOS relocates at load time, and not with
   a 16-bit offset from the PC as in the "small" model of the Rust probe. So code, data, bss and
   assets can sit in separate hunks, and the code can exceed 32 KB. _start goes first, because
   AmigaDOS starts from the first byte of the first hunk. */
SECTIONS {
  .text : { *(.text._start) *(.text .text.*) *(.rodata .rodata.*) }
  .data : { *(.data .data.*) }
  .bss : { *(.bss .bss.*) *(COMMON) }
  .assets : { *(.assets) }
  /DISCARD/ : { *(.comment) *(.note*) *(.llvmbc) *(.llvmcmd) }
}
