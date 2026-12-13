use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let mut out: Option<PathBuf> = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" => out = args.next().map(PathBuf::from),
            _ => {
                eprintln!("usage: camera-ref --out <dir>");
                return ExitCode::from(2);
            }
        }
    }
    let Some(out) = out else {
        eprintln!("usage: camera-ref --out <dir>");
        return ExitCode::from(2);
    };
    match camera_ref::render_all(&out) {
        Ok(frames) => {
            for (name, fnv, path) in frames {
                println!("REF scn={} fnv={:08x} file={}", name, fnv, path.display());
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
