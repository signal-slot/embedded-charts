# Text in a colour the user cannot set

Checked on `main` at `c8a8eff` with host programs (no emulator, no board). The
colour types were `BinaryColor` and `Rgb565`. `src/` is not edited here.

**Since then** (checked on `d6257b8`):

- **Pie and donut title, fixed in part on `main`** by `af7b459` "fix: draw a pie
  title that can be seen on a black background". The title is visible on black if
  a config with a black `background_color` is passed to `draw` (66 pixels). It is
  still invisible on black only if no background is passed (0 pixels).
- **Axis and legend labels: still open** (0 pixels on black in the example).
- **`axis-label-colour.patch` no longer applies.** Use
  [`../patch-order/axis-label-colour.on-axes-branch.patch`](../patch-order/axis-label-colour.on-axes-branch.patch)
  (see [Patches](#patches)).

The rest is as written on `c8a8eff`, except where it names this update.

`src/` draws text at five places. Four use a hard-coded `Rgb565::BLACK`, which
is `BinaryColor::Off`: on a black background **not one text pixel is visible**.

## The places

| # | Source line | What | Public calls that draw it | Setting that should reach it | State on `main` | Fix on a review branch |
|---|---|---|---|---|---|---|
| 1 | `src/axes/linear.rs:593` (drawn at 598) | axis labels | `LineChart::draw`, `CurveChart::draw`, `AnimatedLineChart::draw` with `with_x_axis` / `with_y_axis`; `Axis::draw` on a `LinearAxis`; `LinearAxis::draw_axis_only` | `AxisStyle::labels.color` (`LabelStyle::new`, `with_color`) | **ignored setting**; [patch](../patch-order/axis-label-colour.on-axes-branch.patch) | none found |
| 1b | the same line | axis labels | `AxisRenderer::draw_label` on a `DefaultAxisRenderer`, called directly | none: the call takes no style | **no setting** | none found |
| 2 | `src/legend/traits.rs:313-316` (drawn at 318) | legend labels | `DefaultLegendRenderer::render` | `LegendStyle::text.color` (`DefaultLegend::set_style`) | **ignored setting**; [patch](legend-text-colour.patch) | fixed in review, see below |
| 2b | the same lines | legend labels | `DefaultLegendRenderer::render_entry` | none: the call takes no style | **no setting** | none; the fix in review keeps black here (documented there) |
| 3 | `src/legend/traits.rs:462-465` (drawn at 467) | legend labels | `StandardLegendRenderer::render` | `LegendStyle::text.color` (`StandardLegend::set_style`) | **ignored setting**; [patch](legend-text-colour.patch) | fixed in review, see below |
| 3b | the same lines | legend labels | `StandardLegendRenderer::render_entry` | none: the call takes no style | **no setting** | as 2b |
| 4 | `src/chart/pie.rs:1207` (drawn at 1216) | pie and donut title | `PieChart::draw` with `PieChartBuilder::with_title` | none: neither `ChartConfig` nor `PieChartStyle` has a text colour, and no chart takes a `Theme` | **no setting** | partly fixed **on `main`** by `af7b459`, see above |
| 5 | `src/render/base.rs:634` | any text | `render::text::TextRenderer::draw_text`, `draw_centered_text` | the `MonoTextStyle` the caller passes | **settable** | not needed |

Nothing else in `src/` draws text (searched for `Text::`, `MonoTextStyle`,
`FONT_`, `mono_font` and `draw_label`):

- **Chart titles**: only `PieChart` draws one. The other charts store the title
  and do not draw it (documented at `ChartConfig::title`).
- **Data labels**: none are drawn. `PieChartStyle::labels` (`visible`,
  `show_values`, `show_percentage`) draws no text, so it has no colour either.
- **Dashboard titles**: the dashboard types only compute viewports.
- **Compact and custom legends** have no renderer in the library.

`AnimatedLineChart::draw` is listed from the source (it calls the line chart's
`draw`); the example does not run it.

## Review branches

Searched `refs/connected/origin/` as copied for this task.

- "fix: draw legend labels in the text colour and draw the background border",
  not on `main`; its id changes when its branch is made again. With it, as tried
  then, the two `render` rows light 55 pixels on black, the two `render_entry`
  rows still 0. **Prefer this fix** to `legend-text-colour.patch`,
  which conflicts with it and is only for a fix on `main` before it lands.
- "fix: draw a pie title that can be seen on a black background", **since landed
  on `main`** as `af7b459`. The title is
  white if the config passed to `draw` has a black `background_color` (66
  pixels), and **still black if none is passed** (0 pixels), for example when
  the screen is cleared by the caller. It adds no setting.
- "fix: skip axis labels that cannot reach the target", **since landed on
  `main`**, does not change the colour, but `axis-label-colour.patch` conflicts
  with it. The version in `../patch-order/` has the skip check in the shared
  helper `draw_colored_label`.

## Workarounds (no library change)

All are in the example, and all light text pixels on a black screen on `main`.
For a pie title, passing a config with a black `background_color` is now enough.

1. **A draw target that replaces black** (`BlackAs` in the example), for axis
   and legend labels. Wrap the display, draw the chart or legend into the
   wrapper. It replaces *every* black pixel, so clear the screen on the display
   itself and give the chart no black background. Black lines and borders change
   colour too.
2. **A light background** behind the text: `LegendStyle::background.color`, or
   `background_color` on a chart. Settings only.
3. **Pie title**: do not call `with_title`; draw the text with
   embedded-graphics and give the chart the rows below it.
4. **Direct `draw_label` / `render_entry` calls**: draw the text yourself.

## Patches

```sh
git apply tests/no-std-run/findings/patch-order/axis-label-colour.on-axes-branch.patch
git apply tests/no-std-run/findings/label-colour/legend-text-colour.patch
```

Each adds its own test (`tests/axis_label_colour.rs`,
`tests/legend_text_colour.rs`). No public API changes. On `d6257b8` both apply,
together too, the axis test passes, and with both the example lights 138 pixels on
black in the `LineChart`, `CurveChart`, `Axis::draw` and `draw_axis_only` rows
and 55 in the two legend `render` rows. The old `axis-label-colour.patch` is kept
as history. The table below is the trial of the two original patches in a scratch
clone of `c8a8eff`:

| Check | Result |
|---|---|
| `git apply --check`, each patch | passes |
| `axis_label_colour`, without / with the `src/` change | 1 fails / 1 passes |
| `legend_text_colour`, without / with the `src/` change | 2 fail / 2 pass |
| `cargo test`, both patches and the example | 2441 passed, 0 failed |
| `cargo test --all-features`, the same | 3584 passed, 0 failed |
| `cargo fmt --check`, `clippy --all-targets --all-features -D warnings` | clean on the patches |
| `cargo +1.88.0 check --all-features`, `thumbv6m-none-eabi` build | pass |

What changes for users when a patch lands, so it needs a changelog line:

- Default styles keep black labels, so default pictures do not change.
- A colour that was set and ignored now shows. That includes
  `LegendStyle::professional()`, whose text colour is dark grey.
- A label colour equal to the background now hides the labels.

## Proposed API for the places without a setting (not written)

- **Pie title**, the only one with no way at all inside the call: one method,
  `PieChartBuilder::title_color(color: C)`, stored in a private field of
  `PieChart`. Unset means today's choice. It breaks nothing. A public field on
  `ChartConfig` or `PieChartStyle` would break struct literals, because neither
  is `#[non_exhaustive]`.
- **`render_entry` and `draw_label`**: no new API proposed. Their signatures
  take no style; changing them would break every implementor of the traits.
  The styled calls (`render`, `Axis::draw`) are the ones to use.

## Example and its output

[`label_colour.rs`](label_colour.rs) is not built where it lies:

```sh
cp tests/no-std-run/findings/label-colour/label_colour.rs tests/
cargo test --test label_colour -- --nocapture
rm tests/label_colour.rs
```

The frame is 160x128. A count is the number of pixels that the text changed and
that differ from the background. Each case asks for the colour opposite to the
background wherever there is a setting. It asserts only the light-background
controls and the workarounds, so it also passes once the library is fixed.

Output on `c8a8eff` (on `d6257b8` the two "background passed" rows show 66 on
black, for pie and donut in both colour types):

```text
| case | colour type | on black | on light |
|---|---|---|---|
| LineChart::draw, axis labels | BinaryColor | 0 | 106 |
| CurveChart::draw, axis labels | BinaryColor | 0 | 106 |
| Axis::draw | BinaryColor | 0 | 106 |
| LinearAxis::draw_axis_only | BinaryColor | 0 | 106 |
| DefaultAxisRenderer::draw_label | BinaryColor | 0 | 55 |
| DefaultLegendRenderer::render | BinaryColor | 0 | 55 |
| StandardLegendRenderer::render | BinaryColor | 0 | 55 |
| DefaultLegendRenderer::render_entry | BinaryColor | 0 | 55 |
| StandardLegendRenderer::render_entry | BinaryColor | 0 | 55 |
| PieChart::draw, pie title, background passed | BinaryColor | 0 | 66 |
| PieChart::draw, pie title, none passed | BinaryColor | 0 | 66 |
| PieChart::draw, donut title, background passed | BinaryColor | 0 | 66 |
| PieChart::draw, donut title, none passed | BinaryColor | 0 | 66 |
| TextRenderer::draw_text (caller's colour) | BinaryColor | 55 | - |
| LineChart::draw, axis labels | Rgb565 | 0 | 138 |
| CurveChart::draw, axis labels | Rgb565 | 0 | 138 |
| Axis::draw | Rgb565 | 0 | 138 |
| LinearAxis::draw_axis_only | Rgb565 | 0 | 138 |
| DefaultAxisRenderer::draw_label | Rgb565 | 0 | 55 |
| DefaultLegendRenderer::render | Rgb565 | 0 | 55 |
| StandardLegendRenderer::render | Rgb565 | 0 | 55 |
| DefaultLegendRenderer::render_entry | Rgb565 | 0 | 55 |
| StandardLegendRenderer::render_entry | Rgb565 | 0 | 55 |
| PieChart::draw, pie title, background passed | Rgb565 | 0 | 66 |
| PieChart::draw, pie title, none passed | Rgb565 | 0 | 66 |
| PieChart::draw, donut title, background passed | Rgb565 | 0 | 66 |
| PieChart::draw, donut title, none passed | Rgb565 | 0 | 66 |
| TextRenderer::draw_text (caller's colour) | Rgb565 | 55 | - |
| workaround | colour type | on black |
|---|---|---|
| BlackAs, axis labels | BinaryColor | 106 |
| BlackAs, DefaultLegend | BinaryColor | 55 |
| BlackAs, StandardLegend | BinaryColor | 55 |
| own pie title | BinaryColor | 66 |
| light legend background | BinaryColor | 55 |
| BlackAs, axis labels | Rgb565 | 138 |
| BlackAs, DefaultLegend | Rgb565 | 55 |
| BlackAs, StandardLegend | Rgb565 | 55 |
| own pie title | Rgb565 | 66 |
| light legend background | Rgb565 | 55 |
```

With both patches applied, the "on black" column changes in these rows only:
`LineChart`, `CurveChart`, `Axis::draw` and `draw_axis_only` 0 to 138 (both
colour types), both legend `render` rows 0 to 55.
