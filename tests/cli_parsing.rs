use magic_home_rs::cli::Cli;
use clap::Parser;

#[test]
fn parse_discover_command() {
    let cli = Cli::parse_from(["magic-home-rs", "discover"]);
    match cli.command {
        magic_home_rs::cli::Commands::Discover(_) => {}
        _ => panic!("Expected discover command"),
    }
}

#[test]
fn run_cli_state_invalid_return_err() {
    let cli = Cli::parse_from(["magic-home-rs", "state", "127.0.0.1", "flip", "--port", "1234"]);
    let res = magic_home_rs::cli::run(cli);
    assert!(res.is_err());
}
