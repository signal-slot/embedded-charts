/* QEMU mps2-an385 and mps2-an386: code at 0 (SSRAM1), data at 0x20000000
   (SSRAM2/3). Both are larger than used here. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 1M
  RAM   : ORIGIN = 0x20000000, LENGTH = 1M
}
