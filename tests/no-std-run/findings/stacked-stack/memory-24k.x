/* QEMU's microbit machine with 24 KiB RAM (-global nrf51-soc.sram-size=24576).

   The stack is at the bottom of RAM and the static data above it. Nothing is
   mapped below 0x20000000, so a stack overflow faults instead of silently
   overwriting the chart data. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 256K
  STACK : ORIGIN = 0x20000000, LENGTH = 6K
  RAM   : ORIGIN = 0x20000000 + 6K, LENGTH = 18K
}

_stack_end = ORIGIN(STACK);
_stack_start = ORIGIN(STACK) + LENGTH(STACK);
ASSERT(LENGTH(STACK) + LENGTH(RAM) == 24K, "stack and static data must add up to the RAM");
