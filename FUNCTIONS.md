# Function mapping from Go (magic-home) to Rust (magic-home-rs)

This file lists the functions and their locations in the Go `magic-home` library and the planned corresponding Rust API.

## Go functions (magic-home)

- pkg/discover.go
  - func Discover(options DiscoverOptions) (*[]Device, error)
  - func send(conn *net.UDPConn, broadcastAddr *net.UDPAddr)
  - func receive(conn *net.UDPConn, receivedDevice chan<- *Device)
  - func timeout(seconds uint8, done chan<- bool)
- pkg/controller.go
  - func New(ip net.IP, port uint16) (*Controller, error)
  - func (c *Controller) SetState(s State) error
  - func (c *Controller) SetColor(color Color) error
  - func (c *Controller) GetDeviceState() (*DeviceState, error)
  - func (c *Controller) Close() error
- internal/util/util.go
  - func ParseStringToUint8(v string) uint8
- internal/appcli/command.go & flag.go
  - CLI commands: color, state, status, discover
  - Flags: port/broadcastaddr/timeout/json

## Planned Rust API (magic-home-rs)

 - crate `magic_home_rs` (src/lib.rs)
  - pub struct Color { r: u8, g: u8, b: u8, w: u8 }
  - pub struct Device { ip: std::net::IpAddr, id: String, model: String }
  - pub struct DiscoverOptions { broadcast_addr: Option<String>, timeout: Option<u8> }
  - pub fn discover(options: DiscoverOptions) -> Result<Vec<Device>, magic_home_rs::Error>
  - helper functions: send_discover_transport(transport: &T) and receive_one_transport(transport: &T) (generic over `UdpTransport`)
  - trait-based networking: `UdpTransport` and `TcpStreamLike`
  - pub fn discover_with_transport<T: UdpTransport>(transport: &T, options: DiscoverOptions) -> Result<Vec<Device>, magic_home_rs::Error>
  - Controller::from_stream(stream: Box<dyn TcpStreamLike + Send>, ip, port) -> Controller
  - mock types for tests: `MockUdpTransport`, `MockTcpStream`
  - pub struct Controller { ip: IpAddr, port: u16, stream: TcpStream }
  - pub fn Controller::new(ip: IpAddr, port: u16) -> Result<Controller, magic_home_rs::Error>
  - pub fn Controller::set_state(&mut self, state: State) -> Result<(), magic_home_rs::Error>
  - pub fn Controller::set_color(&mut self, color: Color) -> Result<(), magic_home_rs::Error>
  - pub fn Controller::get_device_state(&mut self) -> Result<DeviceState, magic_home_rs::Error>
  - pub fn Controller::close(&mut self) -> Result<(), magic_home_rs::Error>
  - pub enum State { On, Off }
  - pub struct DeviceState { device_type: u8, state: State, led_version_number: u8, mode: u8, slowness: u8, color: Color }

- CLI in `src/cli.rs` and `src/main.rs` will mirror commands and flags from the Go `appcli`:
  - Commands: color, state, status, discover
  - Features ported: discovering spinner ("Discovering" + dots), formatted listing output, JSON formatting for status

## Notes

1. Implement the Rust data types and minimal functions in `src/lib.rs`.
2. Implement `src/cli.rs` and update `src/main.rs` to route to functions.
3. Add unit tests and basic integration tests for CLI option parsing and e2e behavior.

This file will be updated as we make progress and translate logic from the Go repo.
