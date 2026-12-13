/* QEMU mps2-an505 (Cortex-M33), secure aliases: the core boots secure with
 * VTOR at 0x10000000. Code goes into SSRAM1 (4 MiB), data and stack into
 * SSRAM2 at its secure alias 0x38000000.
 *
 * RAM is 64 KiB rather than the board's 24 KiB so that a regression that
 * needs more stack than the board has is still measured instead of crashing.
 */
MEMORY
{
  FLASH : ORIGIN = 0x10000000, LENGTH = 512K
  RAM   : ORIGIN = 0x38000000, LENGTH = 64K
}
