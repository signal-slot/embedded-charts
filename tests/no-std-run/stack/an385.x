/* QEMU mps2-an385, from hw/arm/mps2.c (v8.2.2): SSRAM1 at 0, SSRAM2 and 3 at
   0x20000000. Far more than a small processor has, on purpose: the stack must
   have room for the painted region (REGION in src/measure.rs). */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 4M
  RAM   : ORIGIN = 0x20000000, LENGTH = 4M
}
