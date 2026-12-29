/* QEMU mps2-an385 and mps2-an386 (hw/arm/mps2.c): 4 MiB of SSRAM at 0, where
   the processor reads its vector table, and 4 MiB at 0x20000000. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 1M
  RAM   : ORIGIN = 0x20000000, LENGTH = 128K
}
