/* QEMU's microbit machine (nRF51822) as it is: 256 KiB flash, 16 KiB RAM. Do
   not enlarge them; if the example stops fitting, that is a finding.

   The stack is at the bottom of RAM and the static data above it. Nothing is
   mapped below 0x20000000, so a stack overflow faults instead of silently
   overwriting the chart data. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 256K
  STACK : ORIGIN = 0x20000000, LENGTH = 8704
  RAM   : ORIGIN = 0x20000000 + 8704, LENGTH = 7680
}

_stack_end = ORIGIN(STACK);
_stack_start = ORIGIN(STACK) + LENGTH(STACK);
ASSERT(LENGTH(STACK) + LENGTH(RAM) == 16K, "stack and static data must add up to the RAM");
