/* Linked only, never run: a vector table and room for code and data. */
ENTRY(reset)
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 256K
  RAM   : ORIGIN = 0x20000000, LENGTH = 32K
}
SECTIONS
{
  .vector_table : { KEEP(*(.vectors)) } > FLASH
  .text : { *(.text .text.*) } > FLASH
  .rodata : { *(.rodata .rodata.*) } > FLASH
  .data : { *(.data .data.*) } > RAM
  .bss (NOLOAD) : { *(.bss .bss.* COMMON) } > RAM
  ASSERT(SIZEOF(.data) == 0, "nothing copies .data to RAM")
  /DISCARD/ : { *(.ARM.exidx .ARM.exidx.*) }
}
