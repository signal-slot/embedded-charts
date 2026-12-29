/* QEMU's microbit machine (nRF51822, a Cortex-M0): 256 KiB of flash at 0 and
   16 KiB of RAM at 0x20000000. These are the machine's own sizes, and check.sh
   does not change them. Do not enlarge them here.

   The stack is at the bottom of RAM and the static data (the two stored rows of
   the frame) above it. Nothing is mapped below 0x20000000, so a stack overflow
   locks the processor up instead of overwriting the frame unnoticed. If the
   linker says that RAM overflowed, move the split and keep the sum. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 256K
  STACK : ORIGIN = 0x20000000, LENGTH = 15840
  RAM   : ORIGIN = 0x20003DE0, LENGTH = 544
}

_stack_end = ORIGIN(STACK);
_stack_start = ORIGIN(STACK) + LENGTH(STACK);
ASSERT(_stack_start == ORIGIN(RAM), "the stack must end where the static data begins");
ASSERT(LENGTH(STACK) + LENGTH(RAM) == 16K, "the microbit has 16 KiB of RAM");
ASSERT(LENGTH(FLASH) == 256K, "the microbit has 256 KiB of flash");
