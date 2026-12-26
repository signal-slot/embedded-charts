/* QEMU mps2-an386 (hw/arm/mps2.c, the FPGA_AN386 case): ZBT SSRAM1 is
   4 MB at 0x00000000, where the Cortex-M4 reads its vector table, and ZBT
   SSRAM2&3 is 4 MB at 0x20000000. Both are larger than used here. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 512K
  RAM   : ORIGIN = 0x20000000, LENGTH = 512K
}
