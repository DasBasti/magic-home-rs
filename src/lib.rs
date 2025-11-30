//! Core library for magic-home-rs — a reimplementation of the Go `magic-home` API.
//!
//! This file implements types and functions with the same public surface as the Go
//! project so the CLI and tests can be implemented in a 1:1 manner.

use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{IpAddr, TcpStream, UdpSocket};
mod net;
pub use crate::net::{MockUdpTransport, MockTcpStream};
// Re-export the transport traits so other parts of the crate (like CLI/tests)
// can accept and provide mocks for dependency injection.
pub use crate::net::{UdpTransport, TcpStreamLike};
use crate::net::UdpSocketTransport;
use std::time::{Duration, Instant};

/// RGBW Color representation
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub w: u8,
}

impl Default for Color {
    fn default() -> Self {
        Color { r: 0, g: 0, b: 0, w: 0 }
    }
}

/// Device discovered by the UDP discovery process
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub ip: IpAddr,
    pub id: String,
    pub model: String,
}

/// Options for discovering devices
#[derive(Debug, Clone)]
pub struct DiscoverOptions {
    pub broadcast_addr: Option<String>,
    pub timeout: Option<u8>,
}

impl Default for DiscoverOptions {
    fn default() -> Self {
        DiscoverOptions { broadcast_addr: Some("255.255.255.255".to_string()), timeout: Some(1) }
    }
}

/// Discover Magic Home devices on the network using UDP broadcast
#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    InvalidInput(String),
    Timeout,
    MalformedResponse(String),
    ParseError(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "IO error: {}", e),
            Error::InvalidInput(s) => write!(f, "Invalid input: {}", s),
            Error::Timeout => write!(f, "Operation timed out"),
            Error::MalformedResponse(s) => write!(f, "Malformed response: {}", s),
            Error::ParseError(s) => write!(f, "Parse error: {}", s),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<std::num::ParseIntError> for Error {
    fn from(e: std::num::ParseIntError) -> Self {
        Error::ParseError(format!("{}", e))
    }
}

pub fn discover(options: DiscoverOptions) -> Result<Vec<Device>, Error> {
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(Error::Io)?;
    let transport = UdpSocketTransport(socket);
    discover_with_transport(&transport, options)
}

pub fn discover_with_transport<T: UdpTransport>(transport: &T, options: DiscoverOptions) -> Result<Vec<Device>, Error> {
    let broadcast_addr = options
        .broadcast_addr
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "255.255.255.255".to_string());
    let mut timeout_secs = options.timeout.unwrap_or(1);
    if timeout_secs < 1 {
        timeout_secs = 1;
    } else if timeout_secs > 30 {
        timeout_secs = 30;
    }

    transport.set_broadcast(true)?;
    let target = format!("{}:48899", broadcast_addr);
    send_discover_dyn(transport, &target);

    let deadline = Instant::now() + Duration::from_secs(timeout_secs as u64);
    let mut devices: Vec<Device> = Vec::new();
    transport.set_read_timeout(Some(Duration::from_millis(100)))?;

    while Instant::now() < deadline {
        let mut buf = [0u8; 1024];
            match receive_one_dyn(transport, &mut buf) {
            Ok((n, _addr)) => {
                if n == 0 {
                    continue;
                }
                if let Ok(text) = std::str::from_utf8(&buf[..n]) {
                    let parts: Vec<&str> = text.split(',').collect();
                    if parts.len() == 3 {
                        if let Ok(ip) = parts[0].parse::<IpAddr>() {
                            devices.push(Device { ip, id: parts[1].to_string(), model: parts[2].to_string() });
                        }
                    }
                }
            }
            Err(Error::Io(ref e)) if e.kind() == std::io::ErrorKind::WouldBlock => {
                // no data received — keep looping until deadline
            }
            Err(Error::Io(ref e)) if e.kind() == std::io::ErrorKind::TimedOut => break,
            Err(_) => break,
        }
    }

    Ok(devices)
}

/// Same as `discover_with_transport` but accepts trait objects.
pub fn discover_with_dyn(transport: &dyn UdpTransport, options: DiscoverOptions) -> Result<Vec<Device>, Error> {
    let broadcast_addr = options
        .broadcast_addr
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "255.255.255.255".to_string());
    let mut timeout_secs = options.timeout.unwrap_or(1);
    if timeout_secs < 1 {
        timeout_secs = 1;
    } else if timeout_secs > 30 {
        timeout_secs = 30;
    }

    transport.set_broadcast(true)?;
    let target = format!("{}:48899", broadcast_addr);
    send_discover_dyn(transport, &target);

    let deadline = Instant::now() + Duration::from_secs(timeout_secs as u64);
    let mut devices: Vec<Device> = Vec::new();
    transport.set_read_timeout(Some(Duration::from_millis(100)))?;

    while Instant::now() < deadline {
        let mut buf = [0u8; 1024];
            match receive_one_dyn(transport, &mut buf) {
            Ok((n, _addr)) => {
                if n == 0 {
                    continue;
                }
                if let Ok(text) = std::str::from_utf8(&buf[..n]) {
                    let parts: Vec<&str> = text.split(',').collect();
                    if parts.len() == 3 {
                        if let Ok(ip) = parts[0].parse::<IpAddr>() {
                            devices.push(Device { ip, id: parts[1].to_string(), model: parts[2].to_string() });
                        }
                    }
                }
            }
            Err(Error::Io(ref e)) if e.kind() == std::io::ErrorKind::WouldBlock => {
                // no data received — keep looping until deadline
            }
            Err(Error::Io(ref e)) if e.kind() == std::io::ErrorKind::TimedOut => break,
            Err(_) => break,
        }
    }

    Ok(devices)
}

fn send_discover_dyn(transport: &dyn UdpTransport, target: &str) {
    if let Err(e) = transport.send_to(b"HF-A11ASSISTHREAD", target) {
        eprintln!("Error: {}", e);
    }
}

fn receive_one_dyn(transport: &dyn UdpTransport, buf: &mut [u8; 1024]) -> Result<(usize, std::net::SocketAddr), Error> {
    transport.recv_from(buf)
}

/// State of a device: On/Off
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum State {
    On,
    Off,
}

impl From<u8> for State {
    fn from(v: u8) -> Self {
        if v == 1 { State::On } else { State::Off }
    }
}

impl From<State> for u8 {
    fn from(s: State) -> Self {
        match s { State::On => 1, State::Off => 0 }
    }
}

/// DeviceState: mirrors Go's DeviceState structure
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceState {
    pub device_type: u8,
    pub state: State,
    pub led_version_number: u8,
    pub mode: u8,
    pub slowness: u8,
    pub color: Color,
}

/// Controller that connects to the device using TCP
pub struct Controller {
    pub ip: IpAddr,
    pub port: u16,
    stream: Box<dyn TcpStreamLike + Send>,
    command_on: Vec<u8>,
    command_off: Vec<u8>,
    command_color: Vec<u8>,
    command_state: Vec<u8>,
}

impl Controller {
    /// Establish TCP connection to the device
    pub fn new(ip: IpAddr, port: u16) -> Result<Controller, Error> {
        let addr = format!("{}:{}", ip, port);
        let stream = TcpStream::connect(addr).map_err(Error::Io)?;
        let boxed: Box<dyn TcpStreamLike + Send> = Box::new(stream);
        Ok(Controller {
            ip,
            port,
            stream: boxed,
            command_on: vec![0x71, 0x23, 0x94],
            command_off: vec![0x71, 0x24, 0x95],
            command_color: vec![0x31, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
            command_state: vec![0x81, 0x8a, 0x8b, 0x96],
        })
    }

    /// Create a controller from an existing TcpStream-like transport (useful for testing)
    pub fn from_stream(stream: Box<dyn TcpStreamLike + Send>, ip: IpAddr, port: u16) -> Controller {
        Controller {
            ip,
            port,
            stream,
            command_on: vec![0x71, 0x23, 0x94],
            command_off: vec![0x71, 0x24, 0x95],
            command_color: vec![0x31, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
            command_state: vec![0x81, 0x8a, 0x8b, 0x96],
        }
    }

    /// Set state to On/Off
    pub fn set_state(&mut self, s: State) -> Result<(), Error> {
        let bytes = if s == State::On { &self.command_on } else { &self.command_off };
        self.stream.write_all(bytes).map_err(Error::Io)
    }

    /// Set a RGBW color
    pub fn set_color(&mut self, color: Color) -> Result<(), Error> {
        let mut bytes = self.command_color.clone();
        bytes[1] = color.r;
        bytes[2] = color.g;
        bytes[3] = color.b;
        bytes[4] = color.w;

        let sum: u8 = bytes.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        bytes.push(sum);
        self.stream.write_all(&bytes).map_err(Error::Io)
    }

    /// Request the device state and parse the response
    pub fn get_device_state(&mut self) -> Result<DeviceState, Error> {
        self.stream.write_all(&self.command_state).map_err(Error::Io)?;
        let mut buf = vec![0u8; 14];
        // Try to read available bytes into the buffer, do not block for multiple reads.
        let n = match self.stream.read(&mut buf) {
            Ok(n) => n,
            Err(e) => return Err(Error::Io(e)),
        };
        if n < 14 {
            return Err(Error::MalformedResponse(format!("short response: {} bytes", n)));
        }

        let device_type = buf[1];
        let state = if buf[2] == 0x23 { State::On } else { State::Off };
        let mode = buf[3];
        let slowness = buf[5];
        let color = Color { r: buf[6], g: buf[7], b: buf[8], w: buf[9] };
        let led_version_number = buf[10];

        Ok(DeviceState { device_type, state, led_version_number, mode, slowness, color })
    }

    /// Close the connection
    pub fn close(&mut self) -> Result<(), Error> {
        // the trait returns Result<(), Error>, forward it.
        self.stream.shutdown()
    }
}

/// Parse a string to u8 — utility used by CLI (mirrors `ParseStringToUint8`)
pub fn parse_string_to_u8(v: &str) -> Result<u8, Error> {
    v.parse::<u8>().map_err(|e| Error::ParseError(format!("{}", e)))
}

/// Build the command bytes for a color update without sending it.
/// This is helpful for unit testing the correctness of the command buffer.
pub fn build_color_command(color: Color) -> Vec<u8> {
    let mut bytes = vec![0x31, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00u8];
    bytes[1] = color.r;
    bytes[2] = color.g;
    bytes[3] = color.b;
    bytes[4] = color.w;
    let sum: u8 = bytes.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
    bytes.push(sum);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MockUdpTransport, MockTcpStream};

    #[test]
    fn parse_string_to_u8_test() {
        assert_eq!(parse_string_to_u8("255").unwrap(), 255u8);
        assert!(parse_string_to_u8("abc").is_err());
        assert!(parse_string_to_u8("300").is_err());
    }

    #[test]
    fn build_color_command_test() {
        let c = Color { r: 1, g: 2, b: 3, w: 4 };
        let bytes = build_color_command(c);
        assert_eq!(bytes.len(), 9);
        assert_eq!(bytes[1], 1u8);
        assert_eq!(bytes[2], 2u8);
        assert_eq!(bytes[3], 3u8);
        assert_eq!(bytes[4], 4u8);
    }

    #[test]
    fn discover_with_mock_transport() {
        let replies = vec![b"127.0.0.1,device123,modelX".to_vec()];
        let transport = MockUdpTransport::new(replies);
        let devices = discover_with_transport(&transport, DiscoverOptions::default()).expect("discover failed");
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].id, "device123");
    }

    #[test]
    fn controller_with_mock_stream_set_color_and_get_state() {
        // prepare a mock TCP stream with a response to state read
        let mut response = vec![0u8; 14];
        response[1] = 5; // device type
        response[2] = 0x23; // on
        response[3] = 2; // mode
        response[5] = 10; // slowness
        response[6] = 9; response[7] = 8; response[8] = 7; response[9] = 6; response[10] = 1;
        let mock = MockTcpStream::new(vec![response]);
        let box_stream: Box<dyn TcpStreamLike + Send> = Box::new(mock);
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        let mut controller = Controller::from_stream(box_stream, ip, 5577);
        controller.set_color(Color { r: 10, g: 20, b: 30, w: 40 }).expect("set_color failed");
        // now call get_device_state
        let ds = controller.get_device_state().expect("get device state failed");
        assert_eq!(ds.device_type, 5);
        assert_eq!(ds.state, State::On);
    }

    #[test]
    fn discover_with_no_replies_returns_empty() {
        let transport = MockUdpTransport::new(vec![]);
        let devices = discover_with_transport(&transport, DiscoverOptions { broadcast_addr: Some("127.0.0.1".to_string()), timeout: Some(1) }).expect("discover failed");
        assert!(devices.is_empty());
    }

    #[test]
    fn discover_with_multiple_replies_returns_all() {
        let replies = vec![b"127.0.0.1,device1,modelA".to_vec(), b"127.0.0.1,device2,modelB".to_vec()];
        let transport = MockUdpTransport::new(replies);
        let devices = discover_with_transport(&transport, DiscoverOptions { broadcast_addr: Some("127.0.0.1".to_string()), timeout: Some(1) }).expect("discover failed");
        assert_eq!(devices.len(), 2);
    }

    #[test]
    fn mock_tcp_stream_set_color_writes_buffer() {
        let mock = MockTcpStream::new(vec![vec![0u8; 14]]);
        let written = mock.written.clone();
        let box_stream: Box<dyn TcpStreamLike + Send> = Box::new(mock);
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        let mut controller = Controller::from_stream(box_stream, ip, 5577);
        controller.set_color(Color { r: 10, g: 20, b: 30, w: 40 }).expect("set color failed");
        let lock = written.lock().unwrap();
        // expect first byte 0x31 (color command) and length at least 9
        assert!(lock.len() >= 9);
        assert_eq!(lock[0], 0x31);
    }

    #[test]
    fn get_device_state_with_short_response_returns_malformed() {
        let mock = MockTcpStream::new(vec![vec![0u8; 5]]);
        let box_stream: Box<dyn TcpStreamLike + Send> = Box::new(mock);
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        let mut controller = Controller::from_stream(box_stream, ip, 5577);
        let res = controller.get_device_state();
        assert!(matches!(res, Err(Error::MalformedResponse(_))));
    }

    #[test]
    fn get_device_state_with_no_read_returns_io_error() {
        // mock with empty reads
        let mock = MockTcpStream::new(vec![]);
        let box_stream: Box<dyn TcpStreamLike + Send> = Box::new(mock);
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        let mut controller = Controller::from_stream(box_stream, ip, 5577);
        let res = controller.get_device_state();
        assert!(matches!(res, Err(Error::Io(_))));
    }
}

// Re-export or expose the CLI as part of the library.
// This makes the CLI available to integration tests as `magic_home_rs::cli`.
pub mod cli;
