/* QEMU mps2-an385 (hw/arm/mps2.c): SSRAM1 at 0, SSRAM2 and 3 at 0x20000000.
   Used whole: the image does not show what fits a small processor. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 4M
  RAM   : ORIGIN = 0x20000000, LENGTH = 4M
}
