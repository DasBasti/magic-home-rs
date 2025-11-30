use std::io::{Read, Write};
// cleaned duplicate import removed
use std::thread;
use std::time::Duration;

use magic_home_rs::{discover, build_color_command, Color, Controller, DiscoverOptions, State};
use magic_home_rs::Error;

use serial_test::serial;

#[test]
#[serial]
fn discover_with_mock_server() {
    // Start a UDP server that listens on 127.0.0.1:48899 and replies to the discovery packet
    let server_handle = thread::spawn(|| {
        let socket = UdpSocket::bind("127.0.0.1:48899").expect("bind udp failed");
        let mut buf = [0u8; 1024];
        let (n, src) = socket.recv_from(&mut buf).expect("recv_from failed");
        let msg = std::str::from_utf8(&buf[..n]).unwrap();
        if msg == "HF-A11ASSISTHREAD" {
            let reply = "127.0.0.1,device123,modelX";
            let _ = socket.send_to(reply.as_bytes(), src);
        }
    });

    // Give the server a moment to start
    thread::sleep(Duration::from_millis(50));

    let options = DiscoverOptions { broadcast_addr: Some("127.0.0.1".to_string()), timeout: Some(1) };
    let devices = discover(options).expect("discover failed");

    assert!(!devices.is_empty());
    let d = &devices[0];
    assert_eq!(d.id, "device123");
    assert_eq!(d.model, "modelX");

    let _ = server_handle.join();
}

#[test]
fn controller_set_color_and_get_state_with_mock_server() {
    // Start a TCP server that accepts one connection and validates incoming bytes
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind failed");
    let addr = listener.local_addr().unwrap();

    let server_handle = thread::spawn(move || {
        if let Ok((mut stream, _peer)) = listener.accept() {
            // Read the set_color command (should be at least 8-9 bytes)
            let mut buf = [0u8; 1024];
            let n = stream.read(&mut buf).unwrap_or(0);
            if n > 0 {
                let got = buf[..n].to_vec();
                let expected = build_color_command(Color { r: 10, g: 20, b: 30, w: 40 });
                assert_eq!(got, expected);
            }
        }
    });

    // Let the server start
    thread::sleep(Duration::from_millis(50));

    let ip = addr.ip();
    let port = addr.port();
    let mut controller = Controller::new(ip, port).expect("controller new failed");
    controller.set_color(Color { r: 10, g: 20, b: 30, w: 40 }).expect("set_color failed");
    // Close the controller
    let _ = controller.close();

    let _ = server_handle.join();
}

#[test]
fn controller_get_device_state_mock_response() {
    // Start a TCP server that accepts a connection, reads the state command, and writes a 14 byte response
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind failed");
    let addr = listener.local_addr().unwrap();

    let server_handle = thread::spawn(move || {
        if let Ok((mut stream, _peer)) = listener.accept() {
            // Read request from client
            let mut buf = [0u8; 1024];
            let n = stream.read(&mut buf).unwrap_or(0);
            if n > 0 && buf[0] == 0x81 {
                // Build 14 bytes response similar to Go implementation:
                // idx: 0..13, where index 1 is device type, index 2 indicates state (0x23 = on), 3 mode, 5 slowness, 6..9 color, 10 led_version
                let mut response = vec![0u8; 14];
                response[1] = 5; // device type
                response[2] = 0x23; // state: on
                response[3] = 2; // mode
                response[5] = 10; // slowness
                response[6] = 9; // R
                response[7] = 8; // G
                response[8] = 7; // B
                response[9] = 6; // W
                response[10] = 1; // version

                let _ = stream.write_all(&response);
            }
        }
    });

    // Let the server start
    thread::sleep(Duration::from_millis(50));

    let ip = addr.ip();
    let port = addr.port();
    let mut controller = Controller::new(ip, port).expect("controller new failed");
    let ds = controller.get_device_state().expect("get_device_state failed");

    assert_eq!(ds.device_type, 5);
    assert_eq!(ds.state, State::On);
    assert_eq!(ds.mode, 2);
    assert_eq!(ds.slowness, 10);
    assert_eq!(ds.color.r, 9);
    assert_eq!(ds.color.g, 8);
    assert_eq!(ds.color.b, 7);
    assert_eq!(ds.color.w, 6);

    let _ = server_handle.join();
}

#[test]
#[serial]
fn discover_malformed_udp_does_not_panic_and_returns_empty() {
    let server_handle = thread::spawn(|| {
        let socket = UdpSocket::bind("127.0.0.1:48899").expect("bind udp failed");
        let mut buf = [0u8; 1024];
        let (n, src) = socket.recv_from(&mut buf).expect("recv_from failed");
        let msg = std::str::from_utf8(&buf[..n]).unwrap();
        if msg == "HF-A11ASSISTHREAD" {
            // reply with malformed string (no id & model)
            let reply = "127.0.0.1,onlyone";
            let _ = socket.send_to(reply.as_bytes(), src);
        }
    });

    // Give the server a moment to start
    thread::sleep(Duration::from_millis(50));

    let options = DiscoverOptions { broadcast_addr: Some("127.0.0.1".to_string()), timeout: Some(1) };
    let devices = discover(options).expect("discover failed");
    // malformed reply should be ignored and not panic — return zero devices
    assert!(devices.is_empty());

    let _ = server_handle.join();
}

#[test]
fn controller_get_device_state_short_response_errors_with_malformed() {
    // Start a TCP server that accepts a connection, reads the state command, and writes a short response
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind failed");
    let addr = listener.local_addr().unwrap();

    let server_handle = thread::spawn(move || {
        if let Ok((mut stream, _peer)) = listener.accept() {
            let mut buf = [0u8; 1024];
            let n = stream.read(&mut buf).unwrap_or(0);
            if n > 0 && buf[0] == 0x81 {
                let response = vec![0u8; 5];
                let _ = stream.write_all(&response);
            }
        }
    });

    // Let the server start
    thread::sleep(Duration::from_millis(50));
    let ip = addr.ip();
    let port = addr.port();
    let mut controller = Controller::new(ip, port).expect("controller new failed");
    let res = controller.get_device_state();
    assert!(res.is_err());
    if let Err(e) = res {
        match e {
            Error::MalformedResponse(_) => {},
            _ => panic!("expected MalformedResponse, got {:?}", e),
        }
    }

    let _ = server_handle.join();
}

#[test]
fn controller_set_state_mock_response() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind failed");
    let addr = listener.local_addr().unwrap();

    let server_handle = thread::spawn(move || {
        if let Ok((mut stream, _peer)) = listener.accept() {
            let mut buf = [0u8; 1024];
            let n = stream.read(&mut buf).unwrap_or(0);
            if n >= 3 {
                // expected for on command is [0x71, 0x23, 0x94]
                assert_eq!(&buf[..3], &[0x71, 0x23, 0x94]);
            }
        }
    });

    thread::sleep(Duration::from_millis(50));
    let ip = addr.ip();
    let port = addr.port();
    let mut controller = Controller::new(ip, port).expect("controller new failed");
    controller.set_state(State::On).expect("set_state on failed");
    let _ = controller.close();
    let _ = server_handle.join();
}
use std::net::{TcpListener, UdpSocket};

