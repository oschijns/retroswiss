use clap::{self, Parser};
use retroswiss_common::anyhow;

/// Command-line interface
#[derive(Debug, clap::Parser)]
struct Cli {}

fn main() -> Result<(), anyhow::Error> {
    // Read command-line arguments
    let args = Cli::parse();

    Ok(())
}
