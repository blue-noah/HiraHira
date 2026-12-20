/* The stub of the crunched executable (src/stub.s): its code first, then the decoder it includes,
   in one block that objcopy copies out as raw bytes. Everything is addressed from the PC. */
SECTIONS {
  . = 0;
  .text : { *(.text.stub) *(.text .text.*) }
  /DISCARD/ : { *(.comment) *(.note*) }
}
