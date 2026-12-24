//! What `check` must refuse. Every log here is SYNTHETIC: built from the
//! output of the host program and of chart-bench, with invented times and then
//! damaged on purpose. None of them is a board log.

use chart_bench::{run_command, FrameBuffer, NoProbe, NullTarget, Sink};
use std::{path::PathBuf, process::Command};

const FRDM: &str = "frdm-mcxa153";
const M5: &str = "m5stack-core-basic";
const BOARDS: [&str; 2] = [FRDM, M5];
const LABEL: &str = "# SYNTHETIC test log, not a board log\n";

struct Out(Vec<u8>);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

fn run(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_kernel-reference"))
        .args(args)
        .output()
        .expect("run kernel-reference");
    (
        out.status.code().expect("exit status"),
        String::from_utf8(out.stdout).unwrap(),
    )
}

/// Runs `check` on `log`, with `--partial` if `partial`.
fn check(board: &str, name: &str, partial: bool, log: &str) -> (i32, String) {
    check_file(board, name, partial, &format!("{LABEL}{log}"))
}

/// As [`check`], with `text` as the whole file: the caller labels it.
fn check_file(board: &str, name: &str, partial: bool, text: &str) -> (i32, String) {
    let path =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("strict-{name}-{board}.log"));
    std::fs::write(&path, text).unwrap();
    let path = path.to_str().unwrap();
    if partial {
        run(&[board, "check", "--partial", path])
    } else {
        run(&[board, "check", path])
    }
}

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    line.split_whitespace()
        .find_map(|t| t.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("no {key} in {line}"))
}

/// The kernel lines of the host program with invented times.
fn kernel_lines(board: &str) -> Vec<String> {
    let (code, text) = run(&[board]);
    assert_eq!(code, 0);
    text.lines()
        .map(|l| {
            l.replace("cycles=-", "cycles=1000")
                .replace("stack=-", "stack=100")
                .replace("us=-", "us=10")
        })
        .collect()
}

/// `line`, `bar` and `pie` as the switch protocol would print them, with the
/// checksums chart-bench computes here.
fn chart_lines(board: &str) -> Vec<String> {
    let mut out = Out(Vec::new());
    if board == FRDM {
        run_command(
            b"std",
            &chart_bench::FRDM_MCXA153,
            &mut FrameBuffer::new(),
            &mut NoProbe,
            &mut out,
        );
    } else {
        run_command(
            b"std",
            &chart_bench::M5STACK_CORE_BASIC,
            &mut NullTarget,
            &mut NoProbe,
            &mut out,
        );
    }
    String::from_utf8(out.0)
        .unwrap()
        .lines()
        .filter(|l| l.starts_with("RUN "))
        .map(|l| {
            let scn = field(l, "kind");
            if board == FRDM {
                format!(
                    "RUN scn={scn} sqrt=off sin=off cos=off line=off rect=off i=0 cycles=1000 stack=100 fnv={} lit={}",
                    field(l, "fnv"),
                    field(l, "lit")
                )
            } else {
                format!(
                    "RUN scn={scn} platform=- renderer=- i=0 us=10 fnv={}",
                    field(l, "draw")
                )
            }
        })
        .collect()
}

/// One block of one run for each line.
fn blocks(lines: &[String]) -> String {
    lines.iter().map(|l| format!("{l}\nEND n=1\n")).collect()
}

fn complete(board: &str) -> String {
    let mut lines = kernel_lines(board);
    lines.extend(chart_lines(board));
    blocks(&lines)
}

/// The first kernel line of the FRDM (`K`).
fn k() -> String {
    kernel_lines(FRDM).remove(0)
}

/// Exit 1 with and without `--partial`, and `want` in both reports.
fn refused(board: &str, name: &str, log: &str, want: &str) {
    for partial in [false, true] {
        let (code, report) = check(board, name, partial, log);
        assert_eq!(code, 1, "{name} partial={partial}: {report}");
        assert!(report.contains(want), "{name}: {want:?} not in {report}");
    }
}

#[test]
fn complete_logs_match() {
    for board in BOARDS {
        let log = complete(board);
        // What the firmwares print around the runs.
        let noise = format!(
            "READY board={board} backend=floating-point\nINFO commands: scn <name> | run <n>\n\
             OK scn=k_sqrt\nEND\nRUN board={board} name=line32 draw=00000000\nEND\n# ERR noted by hand\n"
        );
        for (name, log) in [
            ("complete", format!("{noise}{log}")),
            ("complete-crlf", log.replace('\n', "\r\n")),
            ("complete-cr", log.replace('\n', "\r")),
            ("complete-prompt", log.replace("END n=", "Terminal> END n=")),
        ] {
            let (code, report) = check(board, name, false, &log);
            assert_eq!(code, 0, "{name}: {report}");
            assert!(report.contains("chart lines: 3, MATCH 3, DIFF 0, NOREF 0"));
            assert!(!report.contains("MISSING"), "{report}");
        }
    }
}

#[test]
fn error_panic_and_hardfault_lines_are_reported() {
    for (name, line) in [
        ("draw", "ERR draw failed"),
        ("draw-i", "ERR draw failed i=3"),
        ("typo", "ERR unknown command\nEND"),
        ("panic", "PANIC"),
        ("panic-at", "PANIC src/main.rs:12"),
        (
            "hardfault",
            "HARDFAULT pc=00000000 lr=00000000 cfsr=00000000 bfar=00000000 frame=00000000",
        ),
        ("prompt", "Terminal> ERR bad count"),
        ("glued", "RUN scn=k_sqrt sqrt=offHARDFAULT pc=00000000"),
    ] {
        let log = format!("{}{line}\n", blocks(&[k()]));
        let shown = line.lines().next().unwrap();
        let shown = &shown[shown.find("HARDFAULT").unwrap_or(0)..];
        let shown = shown.trim_start_matches("Terminal> ");
        refused(FRDM, name, &log, &format!("FAULT line 4: {shown}"));
    }
}

#[test]
fn a_block_without_end_is_reported() {
    let k = k();
    for (name, log) in [
        ("alone", format!("{k}\n")),
        ("bare-end", format!("{k}\nEND\n")),
        ("next-command", format!("{k}\nOK opt sqrt=on\nEND\n")),
        ("reboot", format!("{k}\nREADY frdm-mcxa153\n")),
        ("twice", format!("{k}\n{k}\nEND n=1\n")),
    ] {
        refused(
            FRDM,
            name,
            &log,
            "BLOCK line 2: no END n= after 1 RUN lines",
        );
    }
}

#[test]
fn a_wrong_end_count_is_reported() {
    let k = k();
    for (name, log, want) in [
        (
            "short",
            format!("{k}\nEND n=25\n"),
            "BLOCK line 2: END n=25 but 1 RUN lines",
        ),
        (
            "none",
            format!("{k}\nEND n=1\nEND n=25\n"),
            "BLOCK line 4: END n=25 but 0 RUN lines",
        ),
        (
            "damaged",
            format!("{k}\nEND n=1x\n"),
            "BLOCK line 2: no END n= after 1 RUN lines",
        ),
    ] {
        refused(FRDM, name, &log, want);
    }
}

#[test]
fn blocks_of_several_runs_match() {
    let k = k();
    let log = format!("{k}\n{}\nEND n=2\n", k.replace(" i=0 ", " i=1 "));
    let (code, report) = check(FRDM, "two-runs", true, &log);
    assert_eq!(code, 0, "{report}");
}

#[test]
fn missing_scenarios_are_listed_and_fail_without_partial() {
    for (board, variants) in [(FRDM, 13), (M5, 20)] {
        let first = kernel_lines(board).remove(0);
        let log = blocks(&[first]);
        let (code, strict) = check(board, "one", false, &log);
        assert_eq!(code, 1, "{strict}");
        let (code, partial) = check(board, "one", true, &log);
        assert_eq!(code, 0, "{partial}");
        for report in [strict, partial] {
            let missing = report.lines().filter(|l| l.starts_with("MISSING ")).count();
            assert_eq!(missing, variants - 1, "{report}");
        }
    }
    let (_, report) = check(FRDM, "names", true, &blocks(&[k()]));
    for line in ["MISSING scn=k_sqrt sqrt=on\n", "MISSING scn=pie\n"] {
        assert!(report.contains(line), "{report}");
    }
    let m5 = kernel_lines(M5).remove(0);
    let (_, report) = check(M5, "names", true, &blocks(&[m5]));
    for line in [
        "MISSING scn=k_line platform=- renderer=tft\n",
        "MISSING scn=bar\n",
    ] {
        assert!(report.contains(line), "{report}");
    }
}

#[test]
fn partial_still_needs_a_compared_line() {
    for (name, log) in [("nothing", ""), ("unknown", "RUN scn=pie i=0\nEND n=1\n")] {
        let (code, report) = check(FRDM, name, true, log);
        assert_eq!(code, 1, "{name}: {report}");
    }
    let chart = blocks(&chart_lines(FRDM)[..1]);
    let (code, report) = check(FRDM, "chart-only", true, &chart);
    assert_eq!(code, 0, "{report}");
}

#[test]
fn a_wrong_chart_checksum_is_a_diff() {
    for board in BOARDS {
        for line in chart_lines(board) {
            let fnv = field(&line, "fnv");
            let wrong = line.replace(fnv, "deadbeef");
            let scn = field(&line, "scn");
            refused(
                board,
                &format!("chart-{scn}"),
                &blocks(&[wrong]),
                &format!("DIFF line 2: scn={scn} expected fnv={fnv}"),
            );
        }
    }
    let line = chart_lines(FRDM).remove(0);
    let lit = field(&line, "lit");
    let wrong = line.replace(&format!("lit={lit}"), "lit=0");
    refused(
        FRDM,
        "chart-lit",
        &blocks(&[wrong]),
        "DIFF line 2: scn=line",
    );
}

#[test]
fn a_chart_line_of_the_other_board_is_noref() {
    for (board, other) in [(FRDM, M5), (M5, FRDM)] {
        let line = chart_lines(other).remove(0);
        refused(board, "other-chart", &blocks(&[line]), "NOREF line 2:");
    }
}

#[test]
fn a_run_line_without_scn_or_board_is_reported() {
    let k = k();
    let damaged = k.replace("scn=k_sqrt", "scm=k_sin");
    for (name, line) in [
        ("key", damaged.clone()),
        ("prompt", format!("Terminal> {damaged}")),
        ("cut", "RUN".to_string()),
        (
            "glued",
            k.replacen("RUN ", "RUNx", 1).replace("scn=", "sc="),
        ),
    ] {
        let log = format!("{}{line}\n", blocks(std::slice::from_ref(&k)));
        refused(FRDM, name, &log, "BADRUN line 4: RUN");
    }
}

#[test]
fn a_record_with_two_spaces_is_still_compared() {
    let line = k().replace("RUN ", "RUN  ");
    let fnv = field(&line, "fnv");
    let wrong = line.replace(fnv, "deadbeef");
    refused(FRDM, "spaces", &blocks(&[wrong]), "DIFF line 2:");
}

#[test]
fn help_describes_the_exit_codes_and_partial() {
    let (code, help) = run(&["--help"]);
    assert_eq!(code, 0);
    for want in ["--partial", "Exit status", "0 ", "1 ", "2 "] {
        assert!(help.contains(want), "{want}: {help}");
    }
}

/// Block of the lines, with the `END` the board would print.
fn block(lines: &[String]) -> String {
    format!("{}\nEND n={}\n", lines.join("\n"), lines.len())
}

/// The first kernel line of the M5 (`M`).
fn m() -> String {
    kernel_lines(M5).remove(0)
}

fn run_i(line: &str, i: u32) -> String {
    line.replace(" i=0 ", &format!(" i={i} "))
}

#[test]
fn a_run_number_is_the_number_of_earlier_run_lines() {
    let (k, m) = (k(), m());
    for (board, name, lines) in [
        (FRDM, "i-gap", [k.clone(), run_i(&k, 24)]),
        (FRDM, "i-no-warmup", [run_i(&k, 1), run_i(&k, 2)]),
        (M5, "i-lost-line", [m.clone(), run_i(&m, 2)]),
    ] {
        refused(board, name, &block(&lines), "BLOCK line");
    }
    let three = block(&[m.clone(), run_i(&m, 1), run_i(&m, 2)]);
    let (code, report) = check(M5, "i-three", true, &three);
    assert_eq!(code, 0, "{report}");
}

#[test]
fn a_run_line_has_the_fields_of_the_board_in_order() {
    let k = k();
    let m = m();
    let line = chart_lines(FRDM).remove(0);
    let chart = chart_lines(M5).remove(0);
    let fnv = field(&k, "fnv");
    for (name, board, bad) in [
        ("lost-i", FRDM, k.replace(" i=0 cycles=1000 stack=100", "")),
        (
            "lost-switches",
            FRDM,
            k.replace(" sin=off cos=off line=off rect=off", ""),
        ),
        ("lost-stack", FRDM, k.replace(" stack=100", "")),
        ("extra", FRDM, format!("{k} x=1")),
        ("extra-word", FRDM, format!("{k} x")),
        (
            "order",
            FRDM,
            k.replace("cycles=1000 stack=100", "stack=100 cycles=1000"),
        ),
        ("switch", FRDM, k.replace("rect=off", "rect=of")),
        ("dash", FRDM, k.replace("cycles=1000", "cycles=-")),
        ("cycles", FRDM, k.replace("cycles=1000", "cycles=1x00")),
        ("zero", FRDM, k.replace("stack=100", "stack=0100")),
        ("sign", FRDM, k.replace("cycles=1000", "cycles=+1000")),
        ("fnv-long", FRDM, k.replace(fnv, &format!("{fnv}0"))),
        ("chart-lost", FRDM, line.replace(" cycles=1000", "")),
        ("m5-lost-us", M5, m.replace(" us=10", "")),
        ("m5-us", M5, m.replace("us=10", "us=")),
        (
            "m5-chart-platform",
            M5,
            chart.replace("platform=-", "platform=native"),
        ),
        (
            "m5-chart-renderer",
            M5,
            chart.replace("renderer=-", "renderer=tft"),
        ),
        (
            "m5-chart-lost",
            M5,
            chart.replace(" renderer=- i=0 us=10", ""),
        ),
    ] {
        refused(board, name, &block(&[bad]), "NOREF line 2:");
    }
}

#[test]
fn a_nul_byte_after_ready_is_a_fault() {
    let k = k();
    let ready = "READY board=frdm-mcxa153 backend=floating-point\n";
    let good = block(std::slice::from_ref(&k));
    for (name, log) in [
        ("nul-run", good.replace("cycles=1000", "cyc\0es=1000")),
        ("nul-end", good.replace("END n", "END\0 n")),
        ("nul-between", format!("{good}E\0RR bad count\nEND\n")),
        ("nul-comment", format!("{good}# \0\n")),
    ] {
        refused(FRDM, name, &format!("{ready}{log}"), "FAULT line");
        // Without a READY line every NUL is one.
        refused(FRDM, &format!("{name}-noready"), &log, "FAULT line");
    }
    let noise = format!("\0\0garbage\0\n\0{ready}{good}");
    let (code, report) = check(FRDM, "nul-noise", true, &noise);
    assert_eq!(code, 0, "{report}");
}

/// A CR ends a line too, so `READY` need not be in the first part of the text
/// up to an LF.
#[test]
fn boot_noise_before_ready_is_allowed_with_cr_line_ends() {
    let ready = "READY board=frdm-mcxa153 backend=floating-point\n";
    let good = block(&[k()]);
    let cr = |text: String| text.replace('\n', "\r");
    for (name, text) in [
        ("cr-noise", cr(format!("{LABEL}\0\0noise\n{ready}{good}"))),
        ("cr-stray", format!("{LABEL}boot\r\0{ready}{good}")),
    ] {
        let (code, report) = check_file(FRDM, name, true, &text);
        assert_eq!(code, 0, "{name}: {report}");
    }
    let after = cr(format!("{LABEL}{ready}{good}\0\n"));
    let (code, report) = check_file(FRDM, "cr-after", true, &after);
    assert_eq!(code, 1, "{report}");
    assert!(report.contains("FAULT line 1: NUL byte"), "{report}");
}

#[test]
fn err_with_a_space_is_a_fault_wherever_it_is() {
    let good = block(&[k()]);
    for (name, extra) in [
        ("after-end", "ENDERR bad count\nEND\n"),
        ("after-ok", "OK scn=k_sinERR unknown scenario\nEND\n"),
        ("colour", "\x1b[31mERR draw failed\n"),
    ] {
        refused(FRDM, name, &format!("{good}{extra}"), "FAULT line 4:");
    }
}

#[test]
fn an_end_line_is_exactly_end_or_end_n() {
    let k = k();
    for (name, end) in [
        ("plus", "END n=+1"),
        ("zero", "END n=01"),
        ("tail", "END n=1 7"),
        ("space", "END  n=1"),
        ("word", "END n=1 x"),
    ] {
        refused(FRDM, name, &format!("{k}\n{end}\n"), "BLOCK line");
    }
    // Also without a block before it.
    let good = block(std::slice::from_ref(&k));
    for (name, end) in [("alone-x", "END x"), ("alone-n", "END n=")] {
        refused(FRDM, name, &format!("{good}{end}\n"), "BLOCK line 4:");
    }
}

#[test]
fn end_n_0_is_an_error() {
    let good = block(&[m()]);
    refused(
        M5,
        "n0",
        &format!("{good}END n=0\n"),
        "BLOCK line 4: END n=0",
    );
}

#[test]
fn another_backend_is_a_fault() {
    let good = block(&[k()]);
    for backend in ["fixed-point", "integer-math", "libm-math", "cordic-math"] {
        let log = format!("READY board=frdm-mcxa153 backend={backend}\n{good}");
        refused(
            FRDM,
            backend,
            &log,
            &format!("FAULT line 2: READY board=frdm-mcxa153 backend={backend}"),
        );
    }
}

#[test]
fn a_diff_says_what_measuring_md_says_about_it() {
    let finding = "a finding to investigate";
    let pixel = "allows 1 px";
    for (board, pick, note) in [
        (FRDM, "scn=k_sin sqrt=off sin=on ", Some(finding)),
        (M5, "scn=k_cos platform=generic ", Some(finding)),
        (M5, "scn=k_line platform=native renderer=none ", Some(pixel)),
        (M5, "scn=k_rect platform=native renderer=none ", Some(pixel)),
        (FRDM, "scn=k_line sqrt=off sin=off cos=off line=on ", None),
        (FRDM, "scn=k_sin sqrt=off sin=off ", None),
        (M5, "scn=k_line platform=generic ", None),
        (M5, "scn=k_line platform=- renderer=tft ", None),
    ] {
        let line = kernel_lines(board)
            .into_iter()
            .find(|l| l.contains(pick))
            .unwrap_or_else(|| panic!("no {pick}"));
        let wrong = line.replace(field(&line, "fnv"), "0badcafe");
        let (code, report) = check(board, "note", true, &block(&[wrong]));
        assert_eq!(code, 1, "{report}");
        let diff = report
            .lines()
            .find(|l| l.starts_with("DIFF "))
            .expect("DIFF");
        match note {
            Some(note) => assert!(
                diff.contains("MEASURING.md") && diff.contains(note),
                "{diff}"
            ),
            None => assert!(!diff.contains("MEASURING.md"), "{diff}"),
        }
    }
}

#[test]
fn correct_logs_in_other_shapes_still_match() {
    for board in BOARDS {
        let ready = format!("READY board={board} backend=floating-point\n");
        let mut lines = kernel_lines(board);
        lines.extend(chart_lines(board));
        let log = format!("{ready}{}", complete(board));
        let prefixed = |p: &str| log.lines().map(|l| format!("{p}{l}\n")).collect::<String>();
        let echoed: String = lines
            .iter()
            .map(|l| format!("run 1\n{l}\nEND n=1\n"))
            .collect();
        let reversed: Vec<_> = lines.iter().rev().cloned().collect();
        // Invented noise of a boot, NUL bytes included before the first READY.
        let boot = "\0\0\u{fffd}ets Jul 29 2019\nrst:0x1 (POWERON_RESET)\n";
        for (name, text) in [
            (
                "timestamps",
                format!("{LABEL}{}", prefixed("[12:00:00.000] ")),
            ),
            ("shape-prompt", format!("{LABEL}{}", prefixed("Terminal> "))),
            ("bom", format!("\u{feff}{LABEL}{log}")),
            ("bom-run", format!("\u{feff}{}{LABEL}", complete(board))),
            ("shape-crlf", format!("{LABEL}{log}").replace('\n', "\r\n")),
            ("boot", format!("{LABEL}{boot}{log}")),
            ("echo", format!("{LABEL}{ready}{echoed}")),
            (
                "reboot",
                format!("{LABEL}{log}rst:0x1\n{ready}{}", complete(board)),
            ),
            ("reordered", format!("{LABEL}{ready}{}", blocks(&reversed))),
        ] {
            let (code, report) = check_file(board, name, false, &text);
            assert_eq!(code, 0, "{name}: {report}");
        }
    }
}

/// No command answers with `END` alone, so one right after an `END` line is
/// what is left of a reply that lost its lines.
#[test]
fn a_bare_end_right_after_an_end_line_is_an_error() {
    let good = block(&[k()]);
    for (name, tail) in [
        ("after-n", "END\n"),
        ("after-blank", "\n# noted by hand\nEND\n"),
        ("after-bare", "OK opt sqrt=on\nEND\nEND\n"),
    ] {
        refused(FRDM, name, &format!("{good}{tail}"), "BLOCK line");
    }
    let replies = "OK opt sqrt=on\nEND\nhelp|list|scn <name>\nEND\nSCN line bar\nEND\n";
    for (name, log) in [
        ("replies", format!("{good}{replies}{good}")),
        (
            "replies-cr",
            format!("{good}{replies}{good}").replace('\n', "\r"),
        ),
    ] {
        let (code, report) = check(FRDM, name, true, &log);
        assert_eq!(code, 0, "{name}: {report}");
    }
}
