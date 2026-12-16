//! Tests of the DrawTarget census example (examples/census.rs).

#[path = "../examples/census.rs"]
#[allow(dead_code)]
mod census;

use chart_bench::{Kind, FRDM_MCXA153, M5STACK_CORE_BASIC, MAX_SERIES, MAX_SLICES};

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    line.split(' ')
        .find_map(|t| t.strip_prefix(key).and_then(|t| t.strip_prefix('=')))
        .unwrap_or_else(|| panic!("no {key} in {line}"))
}

fn num(line: &str, key: &str) -> u64 {
    field(line, key)
        .parse()
        .unwrap_or_else(|_| panic!("bad {key} in {line}"))
}

#[test]
fn one_line_per_scenario_then_end() {
    // The profile's standard set plus min and max of line, bar and pie.
    let expect = [
        FRDM_MCXA153.standard.len(),
        M5STACK_CORE_BASIC.standard.len(),
    ];
    for (board, standard) in census::BOARDS.into_iter().zip(expect) {
        let lines = census::render(board).unwrap();
        assert_eq!(lines.len(), standard + 6 + 1, "{board}: {lines:?}");
        assert_eq!(lines.last().unwrap(), "END");
        let (scn, _) = lines.split_at(lines.len() - 1);
        for l in scn {
            assert!(l.starts_with("CENSUS scn="), "{l}");
            assert!(!l.contains("ok=0"), "{l}");
            assert!(
                Kind::from_bytes(field(l, "kind").as_bytes()).is_some(),
                "{l}"
            );
        }
        // Each standard scenario appears, and the max parameters are drawn.
        assert!(
            scn.iter().any(|l| num(l, "n") == MAX_SERIES as u64),
            "{board}"
        );
        assert!(
            scn.iter().any(|l| num(l, "n") == MAX_SLICES as u64),
            "{board}"
        );
    }
}

#[test]
fn two_runs_are_identical() {
    for board in census::BOARDS {
        assert_eq!(census::render(board), census::render(board), "{board}");
    }
}

#[test]
fn counts_are_non_zero() {
    // A one-point line legitimately draws nothing, so only the standard set
    // (the first lines) must each send something; every board in total too.
    for (board, standard) in [
        (census::BOARDS[0], FRDM_MCXA153.standard.len()),
        (census::BOARDS[1], M5STACK_CORE_BASIC.standard.len()),
    ] {
        let lines = census::render(board).unwrap();
        let sent =
            |l: &String| num(l, "draw_iter") + num(l, "fill") + num(l, "contig") + num(l, "clear");
        for l in &lines[..standard] {
            assert!(sent(l) > 0, "{l}");
            assert!(num(l, "px") + num(l, "fill_px") > 0, "{l}");
        }
        let total: u64 = lines.iter().filter(|l| *l != "END").map(sent).sum();
        assert!(total > 0, "{board}");
    }
}

#[test]
fn unknown_board_is_none() {
    assert!(census::render("nope").is_none());
}
