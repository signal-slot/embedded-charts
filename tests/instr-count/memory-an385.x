/* QEMU mps2-an385 (Cortex-M3), used to run ARMv6-M code: SSRAM1 (4 MiB) at 0,
 * where the core reads its vector table at reset, and SSRAM2/3 (4 MiB) at
 * 0x20000000.
 *
 * Stack is not measured here, so RAM is 256 KiB, as in memory-an505.x.
 */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 512K
  RAM   : ORIGIN = 0x20000000, LENGTH = 256K
}
