//! The host reference example: shape, determinism, and that the checksum
//! wrapper leaves the frame untouched.

#[allow(dead_code)]
#[path = "../examples/reference.rs"]
mod reference;

use chart_bench::*;

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    line.split(' ')
        .find_map(|t| t.strip_prefix(key).and_then(|t| t.strip_prefix('=')))
        .unwrap_or_else(|| panic!("no {key} in {line}"))
}

#[test]
fn std_has_three_ok_runs_and_end() {
    for board in reference::BOARDS {
        let text = reference::reference(board, "std").unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 5, "{text}");
        assert_eq!(lines[0], format!("READY board={board} backend={BACKEND}"));
        for l in &lines[1..4] {
            assert!(l.starts_with("RUN "), "{l}");
            assert_eq!(field(l, "board"), board);
            assert_eq!(field(l, "ok"), "1", "{l}");
            assert_eq!(field(l, "cycles"), "-");
            assert_eq!(field(l, "us"), "-");
            assert_eq!(field(l, "stack"), "-");
        }
        assert_eq!(lines[4], "END");
    }
}

#[test]
fn deterministic() {
    for board in reference::BOARDS {
        assert_eq!(
            reference::reference(board, "std"),
            reference::reference(board, "std")
        );
    }
    assert!(reference::reference("nope", "std").is_none());
}

#[test]
fn mcxa_matches_direct_draw() {
    let text = reference::reference("frdm-mcxa153", "std").unwrap();
    let runs: Vec<&str> = text.lines().filter(|l| l.starts_with("RUN ")).collect();
    assert_eq!(runs.len(), FRDM_MCXA153.standard.len());
    for (line, s) in runs.iter().zip(FRDM_MCXA153.standard.iter()) {
        let mut fb = FrameBuffer::new();
        assert!(draw_scenario(&FRDM_MCXA153, s, &mut fb));
        assert_eq!(field(line, "fnv"), format!("{:08x}", fb.fnv()), "{line}");
        assert_eq!(field(line, "lit"), fb.lit().to_string(), "{line}");
    }
}
