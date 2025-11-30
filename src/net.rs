use crate::Error;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::time::Duration;

/// Abstraction over UDP socket behavior for discover
pub trait UdpTransport: Send + Sync {
    fn set_broadcast(&self, broadcast: bool) -> Result<(), Error>;
    fn send_to(&self, buf: &[u8], target: &str) -> Result<usize, Error>;
    fn set_read_timeout(&self, dur: Option<Duration>) -> Result<(), Error>;
    fn recv_from(&self, buf: &mut [u8]) -> Result<(usize, SocketAddr), Error>;
}

/// Abstraction over a TCP stream used by Controller
pub trait TcpStreamLike: Read + Write + Send {
    fn shutdown(&mut self) -> Result<(), Error>;
}

/// Real UDP transport that wraps std::net::UdpSocket
pub struct UdpSocketTransport(pub UdpSocket);

impl UdpTransport for UdpSocketTransport {
    fn set_broadcast(&self, broadcast: bool) -> Result<(), Error> {
        self.0.set_broadcast(broadcast).map_err(Error::Io)
    }

    fn send_to(&self, buf: &[u8], target: &str) -> Result<usize, Error> {
        self.0.send_to(buf, target).map_err(Error::Io)
    }

    fn set_read_timeout(&self, dur: Option<Duration>) -> Result<(), Error> {
        self.0.set_read_timeout(dur).map_err(Error::Io)
    }

    fn recv_from(&self, buf: &mut [u8]) -> Result<(usize, SocketAddr), Error> {
        self.0.recv_from(buf).map_err(Error::Io)
    }
}

impl TcpStreamLike for TcpStream {
    fn shutdown(&mut self) -> Result<(), Error> {
        std::net::TcpStream::shutdown(self, std::net::Shutdown::Both).map_err(Error::Io)
    }
}

// --------- Mock implementations for testing
use std::collections::VecDeque;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

/// Simple mock UDP transport that will return queued responses
pub struct MockUdpTransport {
    replies: Arc<Mutex<VecDeque<Vec<u8>>>>,
}

impl MockUdpTransport {
    pub fn new(replies: Vec<Vec<u8>>) -> Self {
        Self { replies: Arc::new(Mutex::new(replies.into())) }
    }
}

impl UdpTransport for MockUdpTransport {
    fn set_broadcast(&self, _broadcast: bool) -> Result<(), Error> { Ok(()) }
    fn send_to(&self, _buf: &[u8], _target: &str) -> Result<usize, Error> { Ok(0) }
    fn set_read_timeout(&self, _dur: Option<Duration>) -> Result<(), Error> { Ok(()) }
    fn recv_from(&self, buf: &mut [u8]) -> Result<(usize, SocketAddr), Error> {
        let mut lock = self.replies.lock().unwrap();
        if let Some(next) = lock.pop_front() {
            let n = next.len().min(buf.len());
            buf[..n].copy_from_slice(&next[..n]);
            Ok((n, SocketAddr::new(IpAddr::from([127,0,0,1]), 48899)))
        } else {
            Err(Error::Io(std::io::Error::new(std::io::ErrorKind::WouldBlock, "no data")))
        }
    }
}

/// Simple mock TCP stream for testing Controller behavior.
pub struct MockTcpStream {
    pub written: Arc<Mutex<Vec<u8>>>,
    pub reads: Arc<Mutex<VecDeque<Vec<u8>>>>,
}

impl MockTcpStream {
    pub fn new(responses: Vec<Vec<u8>>) -> Self {
        Self { written: Arc::new(Mutex::new(Vec::new())), reads: Arc::new(Mutex::new(responses.into())) }
    }
}

impl Read for MockTcpStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let mut lock = self.reads.lock().unwrap();
        if let Some(mut v) = lock.pop_front() {
            let n = v.len().min(buf.len());
            // take n bytes
            for i in 0..n { buf[i] = v.remove(0); }
            Ok(n)
        } else {
            Err(std::io::Error::new(std::io::ErrorKind::WouldBlock, "no data"))
        }
    }
}

impl Write for MockTcpStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut lock = self.written.lock().unwrap();
        lock.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

impl TcpStreamLike for MockTcpStream {
    fn shutdown(&mut self) -> Result<(), Error> { Ok(()) }
}
