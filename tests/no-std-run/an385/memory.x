/* QEMU mps2-an385, from the memory map in QEMU's hw/arm/mps2.c (v8.2.2):
 *   0x00000000 .. 0x003fffff  ZBT SSRAM1 (the vector table is read from 0)
 *   0x20000000 .. 0x203fffff  ZBT SSRAM 2&3
 * Both are used whole: the image is not meant to show what fits a small MCU.
 */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 4M
  RAM   : ORIGIN = 0x20000000, LENGTH = 4M
}
