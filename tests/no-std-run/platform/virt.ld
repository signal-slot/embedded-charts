/* QEMU riscv32 virt with -bios none: the reset code jumps to the start of RAM
   at 0x80000000, so _start must be there. Code, data and stack are all in RAM. */
OUTPUT_ARCH(riscv)
ENTRY(_start)

MEMORY
{
  RAM : ORIGIN = 0x80000000, LENGTH = 4M
}

SECTIONS
{
  .text : { KEEP(*(.text.start)); *(.text .text.*) } > RAM
  .rodata : ALIGN(8) { *(.srodata .srodata.* .rodata .rodata.*) } > RAM
  .data : ALIGN(8) {
    PROVIDE(__global_pointer$ = . + 0x800);
    *(.sdata .sdata.* .data .data.*)
  } > RAM
  .bss (NOLOAD) : ALIGN(8) {
    __bss_start = .;
    *(.sbss .sbss.* .bss .bss.* COMMON)
    . = ALIGN(8);
    __bss_end = .;
  } > RAM

  __stack_top = ORIGIN(RAM) + LENGTH(RAM);
  /DISCARD/ : { *(.eh_frame .eh_frame_hdr) }
}
