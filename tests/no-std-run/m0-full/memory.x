/* QEMU's microbit machine (nRF51822, a Cortex-M0) with its memory enlarged by
   check.sh:

     -global nrf51-soc.flash-size=4194304   (4 MiB at 0x00000000)
     -global nrf51-soc.sram-size=262144     (256 KiB at 0x20000000)

   This is NOT the memory of a micro:bit (256 KiB flash, 16 KiB RAM). Without
   the two options the image faults at once.

   The stack is at the bottom of RAM and the static data above it. Nothing is
   mapped below 0x20000000, so a stack overflow locks the processor up instead
   of overwriting the frame buffer unnoticed. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 4M
  STACK : ORIGIN = 0x20000000, LENGTH = 192K
  RAM   : ORIGIN = 0x20030000, LENGTH = 64K
}

_stack_end = ORIGIN(STACK);
_stack_start = ORIGIN(STACK) + LENGTH(STACK);
ASSERT(_stack_start == ORIGIN(RAM), "the stack must end where the static data begins");
ASSERT(LENGTH(STACK) + LENGTH(RAM) == 256K, "must match sram-size in check.sh");
ASSERT(LENGTH(FLASH) == 4M, "must match flash-size in check.sh");
