use magic_home_rs::cli::Cli;
use clap::Parser;

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    magic_home_rs::cli::run(cli)
}
