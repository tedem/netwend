//! Opening and keeping TCP connections, for the proxy and the relay.

use std::io;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use socket2::{SockRef, TcpKeepalive};

/// How long one address gets before the next is tried alongside it. A
/// working address answers well within this; one that swallows packets,
/// such as IPv6 on a network that only pretends to have it, no longer holds
/// up the rest.
const HEAD_START: Duration = Duration::from_millis(300);

/// How many open files Netwend asks the system for. Each connection through
/// the proxy takes two, and macOS starts an app with room for only 256.
const WANTED_DESCRIPTORS: u64 = 10_240;

/// A connection that has been silent this long is asked whether its other
/// end is still there.
const KEEPALIVE_AFTER: Duration = Duration::from_secs(60);
const KEEPALIVE_EVERY: Duration = Duration::from_secs(15);

/// Lets this process hold more open files, up to what the system allows,
/// and returns how many it may hold now. The proxy and the relay take two
/// for each connection, so call it once when the program starts: With the
/// 256 that macOS gives an app, a browser alone runs out. Where the system
/// has no such limit, as on Windows, nothing changes.
pub fn raise_descriptor_limit() -> io::Result<u64> {
    rlimit::increase_nofile_limit(WANTED_DESCRIPTORS)
}

/// Has the system ask a silent connection's other end whether it is still
/// there, so one whose end vanished without a word (a computer that slept,
/// a router that forgot the connection) fails instead of waiting forever.
pub fn keep_alive(stream: &TcpStream) -> io::Result<()> {
    let keepalive = TcpKeepalive::new()
        .with_time(KEEPALIVE_AFTER)
        .with_interval(KEEPALIVE_EVERY);
    SockRef::from(stream).set_tcp_keepalive(&keepalive)
}

/// Whether `error` is a read or write that ran out of time while the
/// connection itself is still good. On Unix that is `WouldBlock`, and
/// `TimedOut` means the connection is dead; Windows says `TimedOut` for
/// both, and a dead connection fails again on the next try.
pub fn is_timeout(error: &io::Error) -> bool {
    let kind = error.kind();
    kind == io::ErrorKind::WouldBlock || (cfg!(windows) && kind == io::ErrorKind::TimedOut)
}

/// Connects to `host:port`, giving each address `timeout`. The addresses
/// are tried in the order the system gives them, each with a head start
/// over the next; the first to connect wins.
pub fn connect(host: &str, port: u16, timeout: Duration) -> io::Result<TcpStream> {
    let addresses: Vec<SocketAddr> = (host, port).to_socket_addrs()?.collect();
    connect_any(&addresses, timeout)
}

/// [`connect`], for addresses already looked up.
pub fn connect_any(addresses: &[SocketAddr], timeout: Duration) -> io::Result<TcpStream> {
    let mut last_error = io::Error::new(io::ErrorKind::NotFound, "host has no addresses");
    // The usual case needs no thread.
    if let [only] = addresses {
        return TcpStream::connect_timeout(only, timeout);
    }
    let (sender, receiver) = mpsc::channel();
    let mut waiting = addresses.iter();
    let mut trying = 0;
    let deadline = Instant::now() + timeout + HEAD_START * addresses.len() as u32;
    loop {
        let next = waiting.next();
        if let Some(address) = next {
            let (address, sender) = (*address, sender.clone());
            let started = thread::Builder::new().spawn(move || {
                // Nobody listens once another address has won; the
                // connection made here then closes.
                let _ = sender.send(TcpStream::connect_timeout(&address, timeout));
            });
            match started {
                Ok(_) => trying += 1,
                Err(error) => last_error = error,
            }
        }
        if trying == 0 {
            if next.is_none() {
                return Err(last_error);
            }
            continue;
        }
        // While addresses are left, the one just started only gets its head
        // start; the last ones get all the time there is.
        let wait = if waiting.len() > 0 {
            HEAD_START
        } else {
            deadline.saturating_duration_since(Instant::now())
        };
        match receiver.recv_timeout(wait) {
            Ok(Ok(stream)) => return Ok(stream),
            Ok(Err(error)) => {
                trying -= 1;
                last_error = error;
            }
            Err(_) if waiting.len() > 0 => {}
            Err(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "the connection timed out",
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn the_descriptor_limit_only_goes_up() {
        let first = raise_descriptor_limit().unwrap();
        assert!(first > 256 || !cfg!(unix), "{first}");
        assert_eq!(raise_descriptor_limit().unwrap(), first);
    }

    #[test]
    fn a_connection_is_kept_alive() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        assert!(!SockRef::from(&stream).keepalive().unwrap());
        keep_alive(&stream).unwrap();
        assert!(SockRef::from(&stream).keepalive().unwrap());
    }

    #[test]
    fn an_address_that_swallows_packets_does_not_hold_up_one_that_answers() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let good = listener.local_addr().unwrap();
        // 192.0.2.0/24 is kept for documentation: Nothing answers there. On
        // a network that refuses it outright the good address comes next
        // just the same.
        let silent: SocketAddr = "192.0.2.1:9".parse().unwrap();
        let started = Instant::now();
        let stream = connect_any(&[silent, good], Duration::from_secs(10)).unwrap();
        assert_eq!(stream.peer_addr().unwrap(), good);
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn the_last_error_comes_back_when_nothing_answers() {
        // Port 1: no listener, and out of reach of the ports tests bind.
        let closed: Vec<SocketAddr> = vec![
            "127.0.0.1:1".parse().unwrap(),
            "127.0.0.1:1".parse().unwrap(),
        ];
        assert!(connect_any(&closed, Duration::from_secs(2)).is_err());
        assert!(connect_any(&[], Duration::from_secs(2)).is_err());
        assert!(connect("127.0.0.1", 1, Duration::from_secs(2)).is_err());
    }
}
