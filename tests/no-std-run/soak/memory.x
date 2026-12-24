/* QEMU mps2-an385: 4 MiB of SSRAM at 0 (code) and 4 MiB at 0x20000000 (data).
   RAM is kept small so that painting and scanning the free stack is cheap. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 1M
  RAM   : ORIGIN = 0x20000000, LENGTH = 128K
}
