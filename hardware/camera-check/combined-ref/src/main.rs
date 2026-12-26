use std::path::PathBuf;
use std::process::ExitCode;

use chart_bench::Kind;
use combined_ref::{compose, parse_order, read_png, write_png, DEFAULT_ORDER};

const USAGE: &str = "usage: combined-ref --in <dir> --out <file.png> [--order line,bar,pie]
  --in     directory with line.png, bar.png and pie.png of camera-ref
  --out    the picture to write
  --order  the order of the runs on the board, default line,bar,pie
           (the last one's label strip is in the picture)
";

struct Args {
    input: PathBuf,
    out: PathBuf,
    order: [Kind; 3],
}

/// `None` for `--help`.
fn parse(mut args: impl Iterator<Item = String>) -> Result<Option<Args>, String> {
    let (mut input, mut out, mut order) = (None, None, None);
    while let Some(a) = args.next() {
        let slot: &mut Option<String> = match a.as_str() {
            "--help" | "-h" => return Ok(None),
            "--in" => &mut input,
            "--out" => &mut out,
            "--order" => &mut order,
            _ => return Err(format!("unknown option '{a}'")),
        };
        let value = args.next().filter(|v| !v.starts_with("--"));
        let value = value.ok_or_else(|| format!("{a} needs a value"))?;
        if slot.replace(value).is_some() {
            return Err(format!("{a} given twice"));
        }
    }
    Ok(Some(Args {
        input: input.ok_or("--in is missing")?.into(),
        out: out.ok_or("--out is missing")?.into(),
        order: order.map_or(Ok(DEFAULT_ORDER), |s| parse_order(&s))?,
    }))
}

fn run(args: &Args) -> Result<(), String> {
    let mut pictures = Vec::new();
    for kind in DEFAULT_ORDER {
        let path = args.input.join(format!("{}.png", kind.as_str()));
        pictures.push((kind, read_png(&path)?));
    }
    let data = compose(args.order, |kind| {
        let found = pictures.iter().find(|p| p.0 == kind);
        &found.expect("all three kinds were read").1
    });
    write_png(&args.out, &data)
}

fn main() -> ExitCode {
    match parse(std::env::args().skip(1)) {
        Ok(None) => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Some(args)) => match run(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("combined-ref: {e}");
                ExitCode::FAILURE
            }
        },
        Err(e) => {
            eprintln!("combined-ref: {e}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
