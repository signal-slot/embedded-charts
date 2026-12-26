/* QEMU mps2-an385: SSRAM1 at 0 for the code, SSRAM2/3 for the data. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 4M
  RAM   : ORIGIN = 0x20000000, LENGTH = 4M
}
