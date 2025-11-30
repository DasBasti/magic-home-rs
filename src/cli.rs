use clap::{Args, Parser, Subcommand};
use std::net::IpAddr;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::io::{Write, stdout};
use crate::UdpTransport;
use crate::TcpStreamLike;
use std::thread;
use std::time::Duration;

use crate::{parse_string_to_u8, Color, Controller, DiscoverOptions, State};

#[derive(Parser, Debug)]
#[command(name = "magic-home-rs", about = "Rust port of magic-home cli")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Set the color of the LED strip
    Color(ColorArgs),
    /// Switch the LED Strip on/off
    State(StateArgs),
    /// Show device status
    Status(StatusArgs),
    /// Discover devices on the network
    Discover(DiscoverArgs),
}

#[derive(Args, Debug)]
pub struct ColorArgs {
    pub ip: IpAddr,
    pub r: String,
    pub g: String,
    pub b: String,
    pub w: String,
    #[arg(short, long, default_value_t = 5577)]
    pub port: u16,
}

#[derive(Args, Debug)]
pub struct StateArgs {
    pub ip: IpAddr,
    pub state: String,
    #[arg(short, long, default_value_t = 5577)]
    pub port: u16,
}

#[derive(Args, Debug)]
pub struct StatusArgs {
    pub ip: IpAddr,
    #[arg(short, long, default_value_t = 5577)]
    pub port: u16,
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct DiscoverArgs {
    #[arg(short, long, default_value_t = 5577)]
    pub port: u16,
    #[arg(short, long, default_value = "255.255.255.255")]
    pub broadcastaddr: String,
    #[arg(short, long, default_value_t = 1)]
    pub timeout: u8,
}

pub fn run(cli: Cli) -> anyhow::Result<()> {
    // Use defaults: real transports and stdout, with spinner enabled
    let mut out = stdout();
    run_with_io(cli, &mut out, None, None, true)
}

/// Run CLI but write output to a provided writer and optionally inject
/// transports for testing. When `udp_transport` is provided, `discover`
/// will query it. When `tcp_stream` is provided, controller commands will
/// use the supplied stream instead of establishing a real TCP connection.
pub fn run_with_io(cli: Cli, writer: &mut dyn Write, udp_transport: Option<&dyn UdpTransport>, tcp_stream: Option<Box<dyn TcpStreamLike + Send>>, show_spinner: bool) -> anyhow::Result<()> {
    match cli.command {
        Commands::Color(a) => {
            let r = parse_string_to_u8(&a.r).map_err(|e| anyhow::anyhow!(e.to_string()))?;
            let g = parse_string_to_u8(&a.g).map_err(|e| anyhow::anyhow!(e.to_string()))?;
            let b = parse_string_to_u8(&a.b).map_err(|e| anyhow::anyhow!(e.to_string()))?;
            let w = parse_string_to_u8(&a.w).map_err(|e| anyhow::anyhow!(e.to_string()))?;
            let mut controller = if let Some(stream) = tcp_stream {
                Controller::from_stream(stream, a.ip, a.port)
            } else {
                Controller::new(a.ip, a.port).map_err(|e| anyhow::anyhow!(e.to_string()))?
            };
            controller.set_color(Color { r, g, b, w }).map_err(|e| anyhow::anyhow!(e.to_string()))?;
            controller.close().map_err(|e| anyhow::anyhow!(e.to_string()))?;
        }
    Commands::State(a) => {
            let state_str = a.state.to_lowercase();
            let state = match state_str.as_str() {
                "on" => State::On,
                "off" => State::Off,
                _ => return Err(anyhow::anyhow!("Invalid state: {}", state_str)),
            };
            let mut controller = if let Some(stream) = tcp_stream {
                Controller::from_stream(stream, a.ip, a.port)
            } else {
                Controller::new(a.ip, a.port).map_err(|e| anyhow::anyhow!(e.to_string()))?
            };
            controller.set_state(state).map_err(|e| anyhow::anyhow!(e.to_string()))?;
            controller.close().map_err(|e| anyhow::anyhow!(e.to_string()))?;
        }
        Commands::Status(a) => {
            let mut controller = if let Some(stream) = tcp_stream {
                Controller::from_stream(stream, a.ip, a.port)
            } else {
                Controller::new(a.ip, a.port).map_err(|e| anyhow::anyhow!(e.to_string()))?
            };
            let state = controller.get_device_state().map_err(|e| anyhow::anyhow!(e.to_string()))?;
            if a.json {
                // Write JSON to the provided writer
                serde_json::to_writer(&mut *writer, &state)?;
                writeln!(writer)?;
            } else {
                writeln!(writer, "Device is: {}", if state.state == State::On { "On" } else { "Off" })?;
                writeln!(writer, "Color:\tR: {} \n\tG: {} \n\tB: {} \n\tW: {}\n", state.color.r, state.color.g, state.color.b, state.color.w)?;
            }
        }
        Commands::Discover(a) => {
            let options = DiscoverOptions { broadcast_addr: Some(a.broadcastaddr), timeout: Some(a.timeout) };
            writeln!(writer, "Discovering")?;
            let done = Arc::new(AtomicBool::new(false));
            let done_clone = done.clone();
            // Only spawn the spinner if the user code requested it (i.e. CLI real run)
            let spinner = if show_spinner {
                Some(thread::spawn(move || {
                    while !done_clone.load(Ordering::SeqCst) {
                        print!(".");
                        let _ = std::io::stdout().flush();
                        thread::sleep(Duration::from_millis(100));
                    }
                }))
            } else {
                None
            };
            let devices = if let Some(ut) = udp_transport {
                crate::discover_with_dyn(ut, options).map_err(|e| anyhow::anyhow!(e.to_string()))?
            } else {
                crate::discover(options).map_err(|e| anyhow::anyhow!(e.to_string()))?
            };
            done.store(true, Ordering::SeqCst);
            if let Some(s) = spinner { let _ = s.join(); }
            if devices.is_empty() {
                writeln!(writer)?;
                writeln!(writer, "No devices discovered.")?;
            } else {
                writeln!(writer)?;
                writeln!(writer, "Discovered the following devices:")?;
                writeln!(writer)?;
                writeln!(writer, "Address    \t| ID         \t| Model")?;
                writeln!(writer, "---------------------------------------")?;
                for d in devices {
                    writeln!(writer, "{}\t| {}\t| {}", d.ip, d.id, d.model)?;
                }
            }
        }
    }

    Ok(())
}
