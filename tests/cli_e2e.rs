use serial_test::serial;
use clap::Parser;
use magic_home_rs::cli::{Cli, run_with_io};
use magic_home_rs::{MockTcpStream, MockUdpTransport};

// E2E test: run the CLI binary `magic-home-rs` and check that the color command sends the expected bytes
#[test]
#[serial]
fn cli_color_sends_expected_bytes() {
    // Create a mock TCP stream and inject it into run_with_io
    let mock = MockTcpStream::new(vec![]);
    let written = mock.written.clone();
    let boxed: Box<dyn magic_home_rs::TcpStreamLike + Send> = Box::new(mock);
    let cli = Cli::parse_from(["magic-home-rs", "color", "127.0.0.1", "1", "2", "3", "4", "--port", "5577"]);
    let mut out = Vec::new();
    run_with_io(cli, &mut out, None, Some(boxed), false).expect("run_with_io failed");
    let lock = written.lock().unwrap();
    assert!(lock.len() >= 9);
    assert_eq!(lock[0], 0x31);
}

// E2E test: run the CLI binary `magic-home-rs` and check that `status` prints JSON when `--json` is set
#[test]
#[serial]
fn cli_status_json_outputs_json() {
    // Start a TCP server to respond with 14 bytes when receiving a state request
    // Test status JSON output using a mock TCP stream that returns a response
    let mut response = vec![0u8; 14];
    response[1] = 5; // device type
    response[2] = 0x23; // state: on
    response[3] = 2; // mode
    response[5] = 10; // slowness
    response[6] = 9; response[7] = 8; response[8] = 7; response[9] = 6; response[10] = 1;
    let mock = MockTcpStream::new(vec![response]);
    let boxed: Box<dyn magic_home_rs::TcpStreamLike + Send> = Box::new(mock);
    let cli = Cli::parse_from(["magic-home-rs", "status", "127.0.0.1", "--port", "5577", "--json"]);
    let mut out = Vec::new();
    run_with_io(cli, &mut out, None, Some(boxed), false).expect("run_with_io failed");
    let s = String::from_utf8(out).unwrap();
    assert!(s.contains("\"device_type\""));
    assert!(s.contains("\"color\""));
}

// E2E test: run the CLI binary `magic-home-rs` and check that `status` prints the human-readable format by default
#[test]
#[serial]
fn cli_status_pretty_outputs_readable_text() {
    // Start a TCP server to respond with 14 bytes when receiving a state request
    // Test pretty status output
    let mut response = vec![0u8; 14];
    response[1] = 5; response[2] = 0x23; response[3] = 2; response[5] = 10;
    response[6] = 9; response[7] = 8; response[8] = 7; response[9] = 6; response[10] = 1;
    let mock = MockTcpStream::new(vec![response]);
    let boxed: Box<dyn magic_home_rs::TcpStreamLike + Send> = Box::new(mock);
    let cli = Cli::parse_from(["magic-home-rs", "status", "127.0.0.1", "--port", "5577"]);
    let mut out = Vec::new();
    run_with_io(cli, &mut out, None, Some(boxed), false).expect("run_with_io failed");
    let s = String::from_utf8(out).unwrap();
    assert!(s.contains("Device is:"));
    assert!(s.contains("Color"));
}

// E2E test: run the CLI binary `magic-home-rs` and check that `discover` finds our mocked UDP responder
#[test]
#[serial]
fn cli_discover_prints_available_devices() {
    // Use a mock UDP responder
    let replies = vec![b"127.0.0.1,device123,modelX".to_vec()];
    let transport = MockUdpTransport::new(replies);
    let cli = Cli::parse_from(["magic-home-rs", "discover", "--broadcastaddr", "127.0.0.1"]);
    let mut out = Vec::new();
    run_with_io(cli, &mut out, Some(&transport), None, false).expect("run_with_io failed");
    let s = String::from_utf8(out).unwrap();
    assert!(s.contains("Discovered the following devices"));
}
