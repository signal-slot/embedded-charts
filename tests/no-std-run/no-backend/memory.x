/* QEMU mps2-an385: code in SSRAM1 at 0, data in SSRAM2/3 at 0x20000000.
   Both are far larger than needed, so the 160x120 RGB565 frame (38400 bytes)
   fits on the stack and no drawing in bands is needed. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 4M
  RAM   : ORIGIN = 0x20000000, LENGTH = 4M
}
