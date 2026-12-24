/* QEMU's microbit machine (nRF51822): 256 KiB flash at 0 and 16 KiB RAM at
   0x20000000. These are the machine's sizes; do not enlarge them.

   The 16 KiB are split with the stack at the bottom and the static data
   above it. Nothing is mapped below 0x20000000, so a stack overflow faults
   instead of silently overwriting the frame buffer. The two lengths must add
   up to 16K. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 256K
  STACK : ORIGIN = 0x20000000, LENGTH = 14K
  RAM   : ORIGIN = 0x20003800, LENGTH = 2K
}

_stack_end = ORIGIN(STACK);
_stack_start = ORIGIN(STACK) + LENGTH(STACK);
ASSERT(_stack_start == ORIGIN(RAM), "the stack must end where the static data begins");
ASSERT(LENGTH(STACK) + LENGTH(RAM) == 16K, "the microbit has 16 KiB RAM");
ASSERT(LENGTH(FLASH) == 256K, "the microbit has 256 KiB flash");
