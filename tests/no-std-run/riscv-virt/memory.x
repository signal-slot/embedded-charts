/* QEMU riscv32 "virt": 128 MiB of RAM at 0x80000000, where the reset code jumps
   to with "-bios none". There is no flash: QEMU loads the ELF file into RAM.
   The sizes are generous on purpose: this image does not measure memory. */
MEMORY
{
  CODE : ORIGIN = 0x80000000, LENGTH = 8M
  RAM  : ORIGIN = 0x80800000, LENGTH = 8M
}
REGION_ALIAS("REGION_TEXT", CODE);
REGION_ALIAS("REGION_RODATA", CODE);
REGION_ALIAS("REGION_DATA", RAM);
REGION_ALIAS("REGION_BSS", RAM);
REGION_ALIAS("REGION_HEAP", RAM);
REGION_ALIAS("REGION_STACK", RAM);
