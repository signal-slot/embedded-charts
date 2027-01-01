/* QEMU mps2-an505, secure aliases: code in SSRAM1 at 0x10000000 (the AN505
   boots from the secure vector table there), data in SSRAM2/3 at 0x38000000.
   The sizes of FLASH and RAM are the MCXA153's, as in
   ../frdm-mcxa153/memory.x. RECORDER is memory the board does not have: the
   recorder's buffer must not take any of the firmware's 24 KiB. */
MEMORY
{
  FLASH    : ORIGIN = 0x10000000, LENGTH = 128K
  RAM      : ORIGIN = 0x38000000, LENGTH = 24K
  RECORDER : ORIGIN = 0x38100000, LENGTH = 64K
}

SECTIONS
{
  .recorder (NOLOAD) : ALIGN(4)
  {
    *(.recorder .recorder.*);
  } > RECORDER
} INSERT AFTER .bss;
