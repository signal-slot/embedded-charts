# Stack growth of the line chart with axes, grid and legend

**State:** open on main (`1e0c9fd`). The [patch](#patch) is not applied: `src/` is
held by other work.

[`stack/check.sh`](../stack/README.md) fails for one operation,
`line_axes_grid_legend`, on both targets with every maths backend. Its budget stays
at 2464 bytes, because most of the excess has no benefit: 672 bytes come from a
second copy of both grids in `GridBuilder::build`. The patch removes them.

**These are emulator results, not on-board results.** thumbv6m code runs on QEMU
`mps2-an385`, a Cortex-M3, and riscv32imac code on QEMU's `virt` machine
(QEMU 8.2.2, rustc 1.101.0).

| `line_axes_grid_legend`, bytes | thumbv6m | riscv32imac |
| --- | --: | --: |
| Near `b89f979`, where the budget was measured | 2240 | 2076 |
| main | 3172 | 2920 |
| main with the patch | **2500** | **2248** |
| budget | 2464 | 2464 |

All five backends give the same figures.

## The cause

Commit `65e2dc8`, "fix: draw grids in the style of their grid system", in
`GridBuilder::build` (`src/grid/builder.rs:171`): **+672 bytes** on both targets
with every backend, thumbv6m 2460 to 3132, riscv32imac 2184 to 2856.

The fix is right: a style set on the system must reach its grids. But `build` hands
it down by changing `self` and then moves the grids into the result. The figures
fit a second copy of both grids, and a program that sets no style pays too, such as
the one measured here.

The commit message accepts about 700 bytes. They are not the price of the fix: a
`build` without any hand-down measures the same 2500 and 2248 bytes as the patch.

## The rest of the growth

This part is the price of wanted changes. Every commit that moved the figure, on
thumbv6m with `floating-point`:

| Commit | Bytes | After | Subject |
| --- | --: | --: | --- |
| `c85efae` | +80 | 2320 | fix: render helpers give right answers for extreme sizes |
| `144bbc7` | -80 | 2240 | fix: keep the line chart's stack use with the extreme-size diamond path |
| `131b77e` | -32 | 2208 | fix: treat a non-finite point of a LineChart as a gap |
| `9f964bd` | -36 | 2172 | perf: draw axis and legend text as solid fills |
| `42378a3` | +64 | 2236 | fix: cut line and curve chart data at the plot area of a fixed range |
| `e02f696` | +8 | 2244 | perf: skip axis labels below the target before formatting them |
| `87092cd` | +24 | 2268 | perf: give plain curve charts their own copy of the drawing code |
| `21fb895` | +24 | 2292 | perf: draw tick-aligned grids without formatting labels |
| `25e5237` | -8 | 2284 | perf: count label characters without core's counter |
| `28c8d2f` | **+160** | 2444 | fix: make ticks and labels of large axis values exact |
| `569a931` | +16 | 2460 | fix: draw a line or curve chart of a single point as a dot |
| `65e2dc8` | **+672** | 3132 | fix: draw grids in the style of their grid system |
| `599f5cd` | +8 | 3140 | fix: clip LineChart to the viewport it is drawn in |
| `8e94011` | +24 | 3164 | fix: clip ScatterChart to the viewport it is drawn in |
| `12df362` | +8 | 3172 | fix: put axis ticks and lines on the right pixel at extreme positions |

`28c8d2f` is the only other large one. It writes labels from the number of the tick
in integers, so that an axis over 1700000000 is labelled correctly.

**The patch alone does not turn the check green**: 2500 is 36 bytes over the budget.
The commit that lands it should also set the budget to **2752**, which the rule of
the stack README gives for 2500, and name `28c8d2f` as the main reason.

## Patch

Base `1e0c9fd`. It builds the system first and hands the style down inside it, with
the code that `GridSystem::set_style` already has. Save the block as a file and run
`git apply <file>` in the root of the repository.

```diff
diff --git a/src/grid/builder.rs b/src/grid/builder.rs
index 4c3c07e2..94b6126a 100644
--- a/src/grid/builder.rs
+++ b/src/grid/builder.rs
@@ -168,23 +168,19 @@ where
     }
 
     /// Build the grid system
-    pub fn build(mut self) -> GridSystem<C> {
-        // The grids draw with the style they hold, so it is handed down. In
-        // place, because moving the grids once more takes a lot of stack.
-        if self.styled {
-            if let Some(ref mut grid) = self.horizontal_grid {
-                grid.inherit_style(&self.style);
-            }
-            if let Some(ref mut grid) = self.vertical_grid {
-                grid.inherit_style(&self.style);
-            }
-        }
-        GridSystem {
+    pub fn build(self) -> GridSystem<C> {
+        // The grids draw with the style they hold, so it is handed down. In the
+        // finished system: changing `self` first costs a copy of both grids.
+        let mut system = GridSystem {
             horizontal: self.horizontal_grid,
             vertical: self.vertical_grid,
             style: self.style,
             enabled: self.enabled,
+        };
+        if self.styled {
+            system.hand_down_style();
         }
+        system
     }
 }
 
diff --git a/src/grid/mod.rs b/src/grid/mod.rs
index 1ece6ce8..4bed35c4 100644
--- a/src/grid/mod.rs
+++ b/src/grid/mod.rs
@@ -133,6 +133,11 @@ impl<C: PixelColor> GridSystem<C> {
     /// style of the system.
     pub fn set_style(&mut self, style: GridStyle<C>) {
         self.style = style;
+        self.hand_down_style();
+    }
+
+    /// Give the style to every grid without one of its own
+    fn hand_down_style(&mut self) {
         if let Some(ref mut grid) = self.horizontal {
             grid.inherit_style(&self.style);
         }
```

Tested on a copy of `1e0c9fd` with the patch:

- `stack/check.sh` with all five backends: every other figure and every checksum is
  unchanged. With the budget 2752, `stack/selftest.sh` passes.
- `scripts/stack_usage_charts.sh --check` (Cortex-M33 code on QEMU `mps2-an505`)
  passes. **On main it fails**: `legendaxesgrid` uses 5176 bytes, its limit is 5160.
  All frames are the same.
- `cargo test` and `cargo test --all-features` pass, among them
  `tests/grid_system_style.rs`; so do fmt, clippy with `-D warnings`, the check with
  Rust 1.88.0 and the `thumbv6m-none-eabi` build.

| Cortex-M33 scenario, bytes | main | with the patch |
| --- | --: | --: |
| `legendaxesgrid` | 5176 | 4496 |
| `linetickgrid`, `linedatagrid` | 4792 | 4120 |
| `scattertickgrid` | 4824 | 4136 |
| `curvemax` | 7468 | 6764 |
| `panelcustomgrid` | 4824 | 4776 |
| `griddashed` | 4540 | **4644** |

Two costs: a chart with a dashed grid needs 104 bytes more (its limit is 5848), and
the stack check's images grow by 228 to 264 bytes of flash.

No stored patch under `findings/` changes `src/grid/builder.rs`.
