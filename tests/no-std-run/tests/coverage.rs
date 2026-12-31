//! No scenario family may disappear from the registry.
//!
//! The host run and the emulated images share the registry, so a scenario
//! removed from it vanishes from both outputs and `compare.sh` still passes.
//! This test runs the registry and requires, by name, at least one scenario for
//! each thing the comparison is meant to cover, and that `scenarios.txt` names
//! every registered scenario. No checksum is stored.

use no_std_run::{all_scenarios, run_all, Body, FrameBuffer, Sink, BACKEND};
use std::collections::{HashMap, HashSet};

/// What must be covered, and the scenario names that cover it. A name ending in
/// `*` stands for every name with that beginning.
const REQUIRED: &[(&str, &[&str])] = &[
    // Not `line_*`: the smoothed line must not stand in for the plain one.
    (
        "line",
        &["line_plain", "line_markers_fill", "line_negative_uneven"],
    ),
    ("smoothed line", &["line_smoothed"]),
    ("curve", &["curve_*"]),
    ("bar", &["bar_*"]),
    ("pie", &["pie_*"]),
    ("donut", &["donut_*"]),
    ("scatter", &["scatter_*"]),
    ("gauge", &["gauge_*"]),
    ("stacked bars", &["stacked_bar_*"]),
    ("stacked lines", &["stacked_lines"]),
    ("heatmap", &["heatmap_*"]),
    ("box plot", &["box_plot"]),
    ("error bars", &["error_bars"]),
    ("axes", &["axes_*"]),
    ("grid", &["grid_*"]),
    ("legend", &["legend_*"]),
    ("dashboard", &["dashboard_*"]),
    ("interaction", &["interact_*"]),
    ("animation", &["anim_*"]),
    ("ring buffer", &["ring_*"]),
    ("aggregation: mean", &["agg_mean", "agg_mean_no_endpoints"]),
    ("aggregation: median", &["agg_median"]),
    ("aggregation: min-max", &["agg_minmax"]),
    ("aggregation: first", &["agg_first"]),
    ("aggregation: last", &["agg_last"]),
    ("aggregation: max", &["agg_max"]),
    ("aggregation: min", &["agg_min"]),
    ("LTTB", &["downsample_lttb"]),
    ("uniform downsampling", &["downsample_uniform*"]),
    ("streaming buffer", &["stream_buffer"]),
    ("streaming source", &["stream_source"]),
    ("streaming pipeline", &["stream_pipeline"]),
    ("streaming chart manager", &["stream_manager"]),
    (
        "logarithmic scale",
        &["scale_log10", "scale_ln", "scale_log2"],
    ),
    ("custom scale", &["scale_custom"]),
    ("gradient fill", &["fill_linear*", "fill_radial*"]),
    ("pattern fill", &["fill_pattern"]),
    ("fluent builders", &["fluent_*"]),
    ("error text", &["error_text"]),
];

/// The library's `anti-aliasing` feature forces the floating-point backend.
const REQUIRED_FLOATING_POINT: &[(&str, &[&str])] = &[("anti-aliased drawing", &["aa_*"])];

fn matches(pattern: &str, name: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(start) => name.starts_with(start),
        None => name == pattern,
    }
}

struct Out(Vec<u8>);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

/// One `RUN` line: the name, `ok` and `lit`.
fn parse(line: &str) -> (&str, &str, &str) {
    let fields: Vec<&str> = line.split(' ').collect();
    let value = |i: usize, key: &str| {
        fields
            .get(i)
            .and_then(|f| f.strip_prefix(key))
            .unwrap_or_else(|| panic!("no {key} in {line:?}"))
    };
    assert_eq!((fields.len(), fields[0]), (5, "RUN"), "{line:?}");
    (value(1, "name="), value(2, "ok="), value(4, "lit="))
}

#[test]
fn every_required_scenario_runs_succeeds_and_draws() {
    let mut out = Out(Vec::new());
    run_all(&mut FrameBuffer::new(), &mut out);
    let out = String::from_utf8(out.0).expect("the output is not UTF-8");
    let runs: Vec<_> = out
        .lines()
        .filter(|l| l.starts_with("RUN "))
        .map(parse)
        .collect();

    // Whether each registered scenario draws a frame.
    let draws: HashMap<&str, bool> = all_scenarios()
        .map(|s| (s.name, matches!(s.body, Body::Draw(_))))
        .collect();

    let mut names = HashSet::new();
    let mut faults = Vec::new();
    for &(name, ok, lit) in &runs {
        if !names.insert(name) {
            faults.push(format!("{name}: the name is used twice"));
        }
        if ok != "1" {
            faults.push(format!("{name}: ok={ok}"));
        }
        match draws.get(name) {
            Some(true) if !lit.parse::<u32>().is_ok_and(|n| n > 0) => {
                faults.push(format!("{name}: a frame with lit={lit}"));
            }
            Some(_) => {}
            None => faults.push(format!("{name}: printed but not registered")),
        }
    }

    let floating_point: &[_] = if cfg!(feature = "floating-point") {
        REQUIRED_FLOATING_POINT
    } else {
        &[]
    };
    for (what, patterns) in REQUIRED.iter().chain(floating_point) {
        if !names
            .iter()
            .any(|name| patterns.iter().any(|p| matches(p, name)))
        {
            faults.push(format!(
                "{what}: no scenario named {}",
                patterns.join(" or ")
            ));
        }
    }

    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

/// The list that the full emulator checks hand to `compare.sh` names every
/// scenario: one left out of it could disappear from both sides unnoticed.
#[test]
fn the_scenario_list_matches_the_registry() {
    let listed: Vec<&str> = include_str!("../scenarios.txt")
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let name = words.next()?;
            words
                .next()
                .is_none_or(|only| only == BACKEND)
                .then_some(name)
        })
        .collect();
    let names: HashSet<&str> = listed.iter().copied().collect();
    assert_eq!(names.len(), listed.len(), "scenarios.txt has a name twice");

    let registered: HashSet<&str> = all_scenarios().map(|s| s.name).collect();
    let unlisted: Vec<_> = registered.difference(&names).collect();
    let unregistered: Vec<_> = names.difference(&registered).collect();
    assert!(
        unlisted.is_empty() && unregistered.is_empty(),
        "with {BACKEND}: add to scenarios.txt {unlisted:?}; listed but not registered {unregistered:?}"
    );
}
