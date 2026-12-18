/* Code and constants in a single section: LLVM's m68k backend addresses .rodata with 16-bit
   PC-relative offsets, which in the Hunk format cannot cross from one hunk to another.
   _start first, because AmigaDOS starts from the first byte of the first hunk. */
SECTIONS {
  .text : { *(.text._start) *(.text .text.*) *(.rodata .rodata.*) }
  .data : { *(.data .data.*) }
  .bss  : { *(.bss .bss.*) *(COMMON) }
  /DISCARD/ : { *(.comment) *(.note*) *(.llvmbc) *(.llvmcmd) }
}
