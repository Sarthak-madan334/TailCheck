use clap::Parser;
use std::process::ExitCode;
use tailcheck_cli::{Args, run};
fn main() -> ExitCode {
    ExitCode::from(run(Args::parse()))
}
