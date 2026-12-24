/* QEMU mps2-an505, secure aliases: the code goes to SSRAM1 at 0x10000000
   (QEMU's AN505 boots with its secure vector table there), data to
   SSRAM2/3 at 0x38000000. Both are larger than used here. */
MEMORY
{
  FLASH : ORIGIN = 0x10000000, LENGTH = 512K
  RAM   : ORIGIN = 0x38000000, LENGTH = 512K
}
