//! Runs the built program. The logs here are SYNTHETIC: host output that the
//! program itself produced (then edited by the test); none is a board log.
//! tests/strict.rs covers what makes `check` refuse a log as a whole.

use std::{
    path::PathBuf,
    process::{Command, Output},
};

const BOARDS: [&str; 2] = ["frdm-mcxa153", "m5stack-core-basic"];
const LABEL: &str = "# SYNTHETIC test log: host output, not a board log\n";

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kernel-reference"))
        .args(args)
        .output()
        .expect("run kernel-reference")
}

fn own_output(board: &str) -> String {
    let out = run(&[board]);
    assert_eq!(out.status.code(), Some(0));
    String::from_utf8(out.stdout).unwrap()
}

/// [`own_output`] with invented numbers where only a board has them.
fn own_log(board: &str) -> String {
    own_output(board)
        .replace("cycles=-", "cycles=1000")
        .replace("stack=-", "stack=100")
        .replace("us=-", "us=10")
}

fn check(board: &str, name: &str, log: &str) -> (i32, String) {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{board}.log"));
    std::fs::write(&path, format!("{LABEL}{log}")).unwrap();
    // The logs here have no chart lines and often not every kernel.
    let out = run(&[board, "check", "--partial", path.to_str().unwrap()]);
    (
        out.status.code().expect("exit status"),
        String::from_utf8(out.stdout).unwrap(),
    )
}

/// The value of `key=` in a line.
fn field<'a>(line: &'a str, key: &str) -> &'a str {
    line.split_whitespace()
        .find_map(|t| t.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("no {key} in {line}"))
}

/// One block of one run for each line.
fn blocks(lines: &str) -> String {
    lines.lines().map(|l| format!("{l}\nEND n=1\n")).collect()
}

#[test]
fn frdm_prints_each_kernel_with_its_switch_off_and_on() {
    let text = own_output(BOARDS[0]);
    let mut lines = text.lines();
    for name in ["sqrt", "sin", "cos", "line", "rect"] {
        for value in ["off", "on"] {
            let line = lines.next().expect("a line");
            assert!(
                line.starts_with(&format!("RUN scn=k_{name} sqrt=")),
                "{line}"
            );
            assert_eq!(field(line, name), value);
            assert_eq!(field(line, "cycles"), "-");
            assert_eq!(field(line, "stack"), "-");
            assert_eq!(field(line, "fnv").len(), 8);
            field(line, "lit");
        }
    }
    assert_eq!(lines.next(), None);
}

#[test]
fn m5_prints_each_platform_and_renderer_value() {
    let got: Vec<_> = own_output(BOARDS[1])
        .lines()
        .map(|l| {
            assert_eq!(field(l, "us"), "-");
            assert_eq!(field(l, "fnv").len(), 8);
            [field(l, "scn"), field(l, "platform"), field(l, "renderer")].join(" ")
        })
        .collect();
    let mut want = Vec::new();
    for scn in ["k_sqrt", "k_sin", "k_cos"] {
        for p in ["native", "generic", "math"] {
            want.push(format!("{scn} {p} -"));
        }
    }
    for scn in ["k_line", "k_rect"] {
        for p in ["native", "generic", "math"] {
            want.push(format!("{scn} {p} none"));
        }
        want.push(format!("{scn} - tft"));
    }
    assert_eq!(got, want);
}

#[test]
fn own_output_matches_with_any_line_end_and_other_lines() {
    for board in BOARDS {
        let own = own_log(board);
        let count = own.lines().count();
        let noise = "READY board=x\nRUN board=x draw=0\nEND\n";
        let log = format!("{noise}{}", blocks(&own));
        for (name, log) in [
            ("lf", log.clone()),
            ("crlf", log.replace('\n', "\r\n")),
            ("cr", log.replace('\n', "\r")),
            ("prompt", log.replace("RUN scn=k_", "Terminal> RUN scn=k_")),
        ] {
            let (code, report) = check(board, name, &log);
            assert_eq!(code, 0, "{name}: {report}");
            assert!(report.contains(&format!(
                "kernel lines: {count}, MATCH {count}, DIFF 0, NOREF 0"
            )));
        }
    }
}

#[test]
fn a_changed_checksum_is_a_diff() {
    for board in BOARDS {
        let own = own_log(board);
        let fnv = field(own.lines().next().unwrap(), "fnv");
        let changed = if fnv == "00000000" {
            "00000001"
        } else {
            "00000000"
        };
        let log = own.replacen(&format!("fnv={fnv}"), &format!("fnv={changed}"), 1);
        let (code, report) = check(board, "changed", &log);
        assert_eq!(code, 1, "{report}");
        assert!(report.contains(&format!("fnv={fnv}")) && report.contains(changed));
        assert!(report.contains(", DIFF 1, NOREF 0"), "{report}");
    }
}

#[test]
fn a_changed_lit_count_is_a_diff() {
    let own = own_log(BOARDS[0]);
    let log = own.replacen("lit=0", "lit=1", 1);
    let (code, report) = check(BOARDS[0], "lit", &log);
    assert_eq!(code, 1, "{report}");
    assert!(report.contains(", DIFF 1, NOREF 0"), "{report}");
}

#[test]
fn switches_of_other_kernels_do_not_matter_on_the_frdm() {
    let own = own_log(BOARDS[0]);
    let line = own.lines().next().unwrap().replace("rect=off", "rect=on");
    let (code, report) = check(BOARDS[0], "leftover", &blocks(&line));
    assert_eq!(code, 0, "{report}");
}

#[test]
fn unknown_and_damaged_lines_are_noref() {
    let own = own_log(BOARDS[0]);
    let first = own.lines().next().unwrap();
    for (name, line) in [
        ("scenario", first.replace("scn=k_sqrt", "scn=k_new")),
        ("value", first.replace("sqrt=off", "sqrt=maybe")),
        ("cut", first[..first.find(" fnv=").unwrap()].to_string()),
        ("twice", format!("{first} fnv=00000000")),
    ] {
        let (code, report) = check(BOARDS[0], name, &format!("{own}{line}\n"));
        assert_eq!(code, 1, "{name}: {report}");
        assert!(report.contains(", DIFF 0, NOREF 1"), "{name}: {report}");
    }
    // A log of the other board has no reference either.
    let (code, report) = check(BOARDS[1], "other", &own);
    assert_eq!(code, 1, "{report}");
    assert!(report.contains("MATCH 0, DIFF 0, NOREF 10"), "{report}");
}

#[test]
fn a_log_without_a_kernel_line_fails() {
    for board in BOARDS {
        let (code, report) = check(board, "empty", "RUN scn=pie i=0 fnv=00000000\nEND n=1\n");
        assert_eq!(code, 1, "{report}");
        assert!(report.contains("no kernel RUN line"), "{report}");
    }
}

#[test]
fn wrong_usage_exits_2() {
    for args in [
        &[][..],
        &["other-board"],
        &["frdm-mcxa153", "check"],
        &["frdm-mcxa153", "verify", "x.log"],
        &["frdm-mcxa153", "check", "a.log", "b.log"],
        &["frdm-mcxa153", "check", "does-not-exist.log"],
    ] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
    }
}
