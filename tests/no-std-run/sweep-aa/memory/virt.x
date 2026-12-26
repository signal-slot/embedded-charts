/* QEMU riscv32 virt (hw/riscv/virt.c): RAM at 0x80000000, where "-bios none"
   starts. Generous sizes: the image does not show what fits a small processor. */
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
