use std::process::ExitCode;

use camera_compare::{parse_args, run, Command, USAGE};

fn main() -> ExitCode {
    match parse_args(std::env::args().skip(1)) {
        Ok(Command::Help) => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Command::Run(args)) => match run(&args) {
            Ok(code) => ExitCode::from(code as u8),
            Err(e) => {
                eprintln!("camera-compare: error: {e}");
                ExitCode::from(2)
            }
        },
        Err(e) => {
            eprintln!("camera-compare: error: {e}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
