/* QEMU mps2-an505, secure aliases: code in SSRAM1 at 0x10000000 (the AN505
   boots from the secure vector table there), data in SSRAM2/3 at 0x38000000.
   The sizes are the MCXA153's, not the emulated machine's: 128 KiB flash and
   24 KiB SRAM, as in ../frdm-mcxa153/memory.x. */
MEMORY
{
  FLASH : ORIGIN = 0x10000000, LENGTH = 128K
  RAM   : ORIGIN = 0x38000000, LENGTH = 24K
}
