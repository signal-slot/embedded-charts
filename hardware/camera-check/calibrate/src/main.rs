use std::process::ExitCode;

use camera_calibrate::{parse_args, run, Command, USAGE};

fn main() -> ExitCode {
    match parse_args(std::env::args().skip(1)) {
        Ok(Command::Help) => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Command::Run(args)) => match run(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("camera-calibrate: {e}");
                ExitCode::from(2)
            }
        },
        Err(e) => {
            eprintln!("camera-calibrate: {e}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
