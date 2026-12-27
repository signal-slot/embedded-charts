/* QEMU mps2-an385: the SSRAM1 block at 0 holds the code and the vector table,
   the SSRAM2/3 block at 0x20000000 the data. Both are 4 MiB. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 4M
  RAM   : ORIGIN = 0x20000000, LENGTH = 4M
}
