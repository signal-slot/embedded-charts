/* The memory of an NXP MCXA153, as in hardware/frdm-mcxa153: 128 KiB flash,
   24 KiB SRAM. The image is only linked and inspected, never run. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 128K
  RAM   : ORIGIN = 0x20000000, LENGTH = 24K
}
