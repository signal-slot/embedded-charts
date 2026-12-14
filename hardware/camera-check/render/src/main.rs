use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: camera-ref [--screen m5stack-core-basic|frdm-mcxa153] --out <dir>";

/// The M5Stack Core Basic screen, the default.
const M5STACK: &str = "m5stack-core-basic";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let mut out: Option<PathBuf> = None;
    let mut screen = M5STACK.to_owned();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" => out = args.next().map(PathBuf::from),
            "--screen" => match args.next() {
                Some(s) if s == M5STACK || s == camera_ref::frdm::SCREEN => screen = s,
                _ => {
                    eprintln!("{USAGE}");
                    return ExitCode::from(2);
                }
            },
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(out) = out else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let res = if screen == M5STACK {
        camera_ref::render_all(&out).map(|frames| {
            for (name, fnv, path) in frames {
                println!("REF scn={} fnv={:08x} file={}", name, fnv, path.display());
            }
        })
    } else {
        camera_ref::render_frdm_all(&out).map(|frames| {
            for f in &frames {
                println!("{}", camera_ref::shield_ref_line(f));
            }
        })
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
