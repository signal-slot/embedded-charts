/* QEMU mps2-an505, secure aliases: SSRAM1 for the code, SSRAM2 for the data. */
MEMORY
{
  FLASH : ORIGIN = 0x10000000, LENGTH = 4M
  RAM   : ORIGIN = 0x38000000, LENGTH = 2M
}
