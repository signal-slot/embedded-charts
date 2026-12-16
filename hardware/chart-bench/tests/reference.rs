//! Tests of the host reference example (examples/reference.rs).

#[path = "../examples/reference.rs"]
#[allow(dead_code)]
mod reference;

use chart_bench::{draw_scenario, FrameBuffer, Kind, Scenario, BACKEND, FRDM_MCXA153};

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    line.split(' ')
        .find_map(|t| t.strip_prefix(key).and_then(|t| t.strip_prefix('=')))
        .unwrap_or_else(|| panic!("no {key} in {line}"))
}

fn kind(s: &str) -> Kind {
    Kind::from_bytes(s.as_bytes()).unwrap_or_else(|| panic!("bad kind {s}"))
}

#[test]
fn std_is_ready_three_ok_runs_and_end() {
    for board in reference::BOARDS {
        let out = reference::render(board, "").unwrap();
        assert!(out.ends_with('\n'), "{out:?}");
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 5, "{out}");
        assert_eq!(
            lines[0],
            format!("READY board={board} backend={BACKEND}"),
            "{out}"
        );
        for (i, run) in lines[1..4].iter().enumerate() {
            assert!(run.starts_with("RUN "), "{run}");
            assert_eq!(field(run, "board"), board, "{run}");
            assert_eq!(field(run, "ok"), "1", "{run}");
            assert_eq!(field(run, "cycles"), "-", "{run}");
            assert_eq!(field(run, "us"), "-", "{run}");
            assert_eq!(field(run, "stack"), "-", "{run}");
            assert_eq!(field(run, "draw").len(), 8, "{run}");
            let k = ["line", "bar", "pie"][i];
            assert_eq!(field(run, "kind"), k, "{run}");
        }
        assert_eq!(lines[4], "END", "{out}");
        // An explicit `std` is the same as no command.
        assert_eq!(reference::render(board, "std").unwrap(), out);
    }
}

#[test]
fn runs_are_reproducible() {
    for board in reference::BOARDS {
        for cmd in ["", "list", "run kind=pie n=7 radius=20", "std reps=2"] {
            let a = reference::render(board, cmd).unwrap();
            let b = reference::render(board, cmd).unwrap();
            assert_eq!(a, b, "{board} {cmd:?}");
        }
    }
}

#[test]
fn commands_other_than_std() {
    let out = reference::render("frdm-mcxa153", "run kind=pie n=7 radius=20").unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert_eq!(field(lines[1], "name"), "pie7r20");
    assert_eq!(field(lines[1], "ok"), "1");
    assert_eq!(lines[2], "END");

    let out = reference::render("m5stack-core-basic", "list").unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 5, "{out}");
    assert!(lines[1..4].iter().all(|l| l.starts_with("SCENARIO ")));
    assert_eq!(lines[4], "END");

    let out = reference::render("frdm-mcxa153", "bogus").unwrap();
    assert!(out.lines().nth(1).unwrap().starts_with("ERR "), "{out}");
    assert!(out.ends_with("END\n"), "{out}");

    assert!(reference::render("no-such-board", "").is_none());
}

#[test]
fn frdm_frame_matches_a_direct_draw_without_the_checksum_wrapper() {
    for cmd in ["", "run kind=pie n=7 radius=20", "run kind=line n=100"] {
        let out = reference::render("frdm-mcxa153", cmd).unwrap();
        let runs: Vec<&str> = out.lines().filter(|l| l.starts_with("RUN ")).collect();
        assert!(!runs.is_empty(), "{out}");
        for run in runs {
            let s = Scenario {
                kind: kind(field(run, "kind")),
                n: field(run, "n").parse().unwrap(),
                radius: field(run, "radius").parse().unwrap(),
            };
            let mut fb = FrameBuffer::new();
            assert!(draw_scenario(&FRDM_MCXA153, &s, &mut fb), "{run}");
            assert_eq!(field(run, "fnv"), format!("{:08x}", fb.fnv()), "{run}");
            assert_eq!(field(run, "lit"), fb.lit().to_string(), "{run}");
            assert!(fb.lit() > 0, "{run}");
        }
    }
}
