use clap::Parser;
use std::process::ExitCode;
use tailcheck_cli::{run, Args};
fn main()->ExitCode { ExitCode::from(run(Args::parse())) }
