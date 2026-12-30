/* QEMU mps2-an505 (Cortex-M33), secure aliases, as in
 * tests/stack-usage-charts. Stack is not measured here, so RAM is 256 KiB,
 * far more than the 24 KiB of the board model.
 */
MEMORY
{
  FLASH : ORIGIN = 0x10000000, LENGTH = 512K
  RAM   : ORIGIN = 0x38000000, LENGTH = 256K
}
