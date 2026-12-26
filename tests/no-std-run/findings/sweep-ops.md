# Operation sweep: streaming metrics that never count

Found by the model comparison of [`sweep-ops`](../sweep-ops/README.md) on
b0995fb. No other new contradiction was found, and **no difference between host
and target**: all sequences are equal for all five backends on both emulated
processors.

The behaviour is the same on the host and does not depend on the maths backend.
It affects programs that show or log these numbers; no chart uses them.

**A fix is already in review**: `1d34117` ("fix: streaming metrics report counted
values and no invented latency") on
`connected/01a2afc3-9135-7080-8eda-d32b1a131578`. Prefer it. An earlier fix of
`dropped_points` alone is `48d9c88`. Neither is on `main`. With the `src/` of
that branch, the model comparison passes and no longer reports the finding.

## 1. `StreamingMetrics::dropped_points` stays 0

Documentation: "Number of points dropped due to buffer overflow"
(`src/data/streaming.rs:148`). Nothing ever writes the field.

Smallest sequences:

```rust
let p = |x| Point2D::new(x, 0.0);

// A full buffer overwrites its oldest point.
let mut buffer = UnifiedStreamingBuffer::<1>::new();
buffer.push(p(1.0))?;
buffer.push(p(2.0))?;
buffer.metrics().dropped_points // 0, one point is gone

// A buffer above its threshold refuses the point.
let config = StreamingConfig::new().with_memory_threshold(0.0);
let mut buffer = UnifiedStreamingBuffer::<2>::with_config(config);
buffer.push(p(1.0))?;
buffer.push(p(2.0)) // Err(BufferFull)
buffer.metrics().dropped_points // 0, one point is lost
```

Source: `push_with_timestamp`, `src/data/streaming.rs:205-242`. It returns early
for a refused point and knows the overwritten one as `evicted`, but counts
neither.

Proposed fix, as in `1d34117`: add 1 for each refused and for each overwritten
point, and say so in the documentation. The assertions of
`tests/streaming_pins.rs` that expect 0 change with it.

## 2. Other metrics without a measurement

Seen while the state was read, not compared with a model. After the calls below,
the fields have these values:

| Field | Documentation | Value |
|---|---|---|
| `StreamingMetrics::current_update_rate` | "Current update rate (Hz)" | always 0 |
| `StreamingMetrics::avg_latency_us` | "Average update latency in microseconds" | 1000 after the first `push` |
| `ManagerMetrics::avg_update_latency_us` | "Average update latency across all charts" | 1000 after the first `update` |
| `PipelineMetrics::total_processed` | "Total data points processed across all sources" | 0 after a source took a point and `update(10)` |
| `PipelineMetrics::sync_events`, `error_count`, `throughput_pps` | events, errors, points per second | always 0 |

Source: `get_current_time_us` (`src/data/streaming.rs:383`, `641` and `1242`)
makes a time out of a counter: points or updates times 1000, or the
`total_processed` that nothing sets. The remaining fields are never written.

Proposed fix, as in `1d34117`: count `total_processed`, remove the invented
latencies, and say "not measured" for the rest, as
`ManagerMetrics::total_memory_usage` already does.
