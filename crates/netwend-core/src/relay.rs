//! A local HTTP proxy that carries every connection through another proxy:
//! the user's own SOCKS5 or HTTP proxy, or the SOCKS5 proxy wireproxy serves
//! for a WireGuard tunnel. This way apps and this computer's proxy settings
//! always get a plain HTTP proxy on 127.0.0.1, as they do with Netwend Tunnel
//! on WARP, and the other proxy's password never leaves Netwend. Connections
//! pass through unchanged.

use std::fmt;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::proxy::{Request, read_head, respond, tunnel};
use crate::tunnel::{OwnProxy, ProxyScheme};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const HEAD_LIMIT: usize = 16 * 1024;
/// Where a test connection goes to see that the other proxy carries traffic.
const PROBE: (&str, u16) = ("www.cloudflare.com", 443);
/// Sends the test connection to another `host:port`, for development: a
/// WireGuard server that cannot reach the internet still has a port to try.
pub const PROBE_ENV: &str = "NETWEND_TUNNEL_PROBE";

/// A running relay. Dropping it stops it; connections already open run
/// until either side closes them.
pub struct Relay {
    upstream: OwnProxy,
    bound: SocketAddr,
    stop: Arc<AtomicBool>,
    accept_loop: Option<JoinHandle<()>>,
}

impl fmt::Debug for Relay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Relay")
            .field("upstream", &self.upstream)
            .field("bound", &self.bound)
            .finish_non_exhaustive()
    }
}

impl Relay {
    /// Listens on a free port of 127.0.0.1 and relays through `upstream`.
    pub fn start(upstream: OwnProxy) -> io::Result<Relay> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let bound = listener.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let accept_loop = thread::spawn({
            let stop = Arc::clone(&stop);
            let upstream = upstream.clone();
            move || {
                for client in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(client) = client else { continue };
                    let upstream = upstream.clone();
                    // A failed connection only concerns that one client.
                    thread::spawn(move || serve(client, &upstream));
                }
            }
        });
        Ok(Relay {
            upstream,
            bound,
            stop,
            accept_loop: Some(accept_loop),
        })
    }

    pub fn address(&self) -> SocketAddr {
        self.bound
    }

    pub fn upstream(&self) -> &OwnProxy {
        &self.upstream
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // The accept loop is blocked waiting; a connection wakes it up.
        let _ = TcpStream::connect_timeout(&self.bound, Duration::from_millis(500));
        if let Some(accept_loop) = self.accept_loop.take() {
            let _ = accept_loop.join();
        }
    }
}

fn serve(mut client: TcpStream, upstream: &OwnProxy) -> io::Result<()> {
    client.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    let (head, rest) = read_head(&mut client)?;
    let Some(request) = Request::parse(&head) else {
        return respond(&mut client, "400 Bad Request");
    };
    let Ok(mut remote) = open(upstream, &request.host, request.port) else {
        return respond(&mut client, "502 Bad Gateway");
    };
    if request.tunnel {
        client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")?;
    } else {
        remote.write_all(request.forwarded_head.as_bytes())?;
    }
    remote.write_all(&rest)?;
    client.set_read_timeout(None)?;
    tunnel(client, remote).map(|_| ())
}

/// Opens a connection to `host:port` through `upstream`. The upstream
/// resolves the name, so DNS goes through it too.
pub fn open(upstream: &OwnProxy, host: &str, port: u16) -> io::Result<TcpStream> {
    let mut stream = connect(&upstream.server)?;
    stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT))?;
    match upstream.scheme {
        ProxyScheme::Socks5 => socks5(&mut stream, upstream, host, port)?,
        ProxyScheme::Http => http_connect(&mut stream, upstream, host, port)?,
    }
    stream.set_read_timeout(None)?;
    stream.set_write_timeout(None)?;
    Ok(stream)
}

/// Opens one connection through `upstream` to a well-known site, trying
/// again until `wait` has passed: a WireGuard tunnel answers only once its
/// handshake is done.
pub fn probe(upstream: &OwnProxy, wait: Duration) -> Result<(), String> {
    let custom = std::env::var(PROBE_ENV).ok();
    let (host, port) = custom
        .as_deref()
        .and_then(|target| target.rsplit_once(':'))
        .and_then(|(host, port)| Some((host, port.parse().ok()?)))
        .unwrap_or(PROBE);
    let started = Instant::now();
    loop {
        let error = match open(upstream, host, port) {
            Ok(_) => return Ok(()),
            Err(error) => error,
        };
        if started.elapsed() >= wait {
            return Err(error.to_string());
        }
        thread::sleep(Duration::from_millis(500));
    }
}

fn connect(server: &str) -> io::Result<TcpStream> {
    let mut last_error = io::Error::new(io::ErrorKind::NotFound, "the proxy's address has no IP");
    for address in server.to_socket_addrs()? {
        match TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
            Ok(stream) => return Ok(stream),
            Err(error) => last_error = error,
        }
    }
    Err(io::Error::new(
        last_error.kind(),
        format!("cannot reach the proxy at {server}: {last_error}"),
    ))
}

fn refused(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::ConnectionRefused, message.into())
}

/// RFC 1928, with username and password from RFC 1929 when there is one.
fn socks5(stream: &mut TcpStream, upstream: &OwnProxy, host: &str, port: u16) -> io::Result<()> {
    let auth = !upstream.username.is_empty();
    stream.write_all(if auth { &[5, 2, 0, 2] } else { &[5, 1, 0] })?;
    let mut choice = [0; 2];
    stream.read_exact(&mut choice)?;
    if choice[0] != 5 {
        return Err(refused("the proxy does not speak SOCKS5"));
    }
    match choice[1] {
        0 => {}
        2 if auth => {
            let (user, pass) = (upstream.username.as_bytes(), upstream.password.as_bytes());
            let mut hello = vec![1, len_u8(user)?];
            hello.extend_from_slice(user);
            hello.push(len_u8(pass)?);
            hello.extend_from_slice(pass);
            stream.write_all(&hello)?;
            let mut answer = [0; 2];
            stream.read_exact(&mut answer)?;
            if answer[1] != 0 {
                return Err(refused("the proxy refused the username or password"));
            }
        }
        2 => return Err(refused("the proxy wants a username and password")),
        _ => {
            return Err(refused(
                "the proxy accepts none of the ways Netwend signs in",
            ));
        }
    }

    let mut request = vec![5, 1, 0];
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            request.push(1);
            request.extend_from_slice(&ip.octets());
        }
        Ok(IpAddr::V6(ip)) => {
            request.push(4);
            request.extend_from_slice(&ip.octets());
        }
        Err(_) => {
            request.extend_from_slice(&[3, len_u8(host.as_bytes())?]);
            request.extend_from_slice(host.as_bytes());
        }
    }
    request.extend_from_slice(&port.to_be_bytes());
    stream.write_all(&request)?;

    let mut reply = [0; 4];
    stream.read_exact(&mut reply)?;
    if reply[1] != 0 {
        return Err(refused(format!(
            "the proxy could not connect to {host}: {}",
            socks5_error(reply[1])
        )));
    }
    // The address the proxy bound, which Netwend has no use for.
    let rest = match reply[3] {
        1 => 4 + 2,
        4 => 16 + 2,
        3 => {
            let mut len = [0; 1];
            stream.read_exact(&mut len)?;
            usize::from(len[0]) + 2
        }
        _ => return Err(refused("the proxy sent an answer Netwend cannot read")),
    };
    stream.read_exact(&mut vec![0; rest])
}

fn socks5_error(code: u8) -> &'static str {
    match code {
        1 => "the proxy failed",
        2 => "the proxy's rules do not allow it",
        3 => "the network is unreachable",
        4 => "the host is unreachable",
        5 => "the connection was refused",
        6 => "the time to live ran out",
        7 => "the proxy does not support connecting",
        8 => "the proxy does not support that kind of address",
        _ => "the proxy gave an unknown error",
    }
}

fn len_u8(bytes: &[u8]) -> io::Result<u8> {
    u8::try_from(bytes.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "longer than 255 bytes"))
}

fn http_connect(
    stream: &mut TcpStream,
    upstream: &OwnProxy,
    host: &str,
    port: u16,
) -> io::Result<()> {
    let target = if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };
    let mut head = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n");
    if !upstream.username.is_empty() {
        let credentials = format!("{}:{}", upstream.username, upstream.password);
        head.push_str(&format!(
            "Proxy-Authorization: Basic {}\r\n",
            base64(credentials.as_bytes())
        ));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;

    // Byte by byte, so nothing the server sends after the head is lost.
    let mut answer = Vec::new();
    let mut byte = [0; 1];
    while !answer.ends_with(b"\r\n\r\n") {
        if answer.len() >= HEAD_LIMIT || stream.read(&mut byte)? == 0 {
            return Err(refused("the proxy closed the connection"));
        }
        answer.push(byte[0]);
    }
    let answer = String::from_utf8_lossy(&answer);
    let status = answer.lines().next().unwrap_or_default().trim();
    match status.split(' ').nth(1) {
        Some("200") => Ok(()),
        // 407 is the standard answer; some proxies send 401.
        Some("407" | "401") => Err(refused("the proxy refused the username or password")),
        _ => Err(refused(format!("the proxy answered {status}"))),
    }
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, byte)| n | u32::from(*byte) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                text.push(char::from(ALPHABET[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn upstream(scheme: ProxyScheme, server: SocketAddr, user: &str) -> OwnProxy {
        OwnProxy {
            scheme,
            server: server.to_string(),
            username: user.into(),
            password: if user.is_empty() {
                String::new()
            } else {
                "secret".into()
            },
        }
    }

    #[test]
    fn base64_pads() {
        assert_eq!(base64(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(base64(b"ab"), "YWI=");
        assert_eq!(base64(b"a"), "YQ==");
    }

    /// A SOCKS5 server that checks the sign-in and the request, then echoes.
    fn socks5_server(user: &'static str) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut hello = [0; 2];
            stream.read_exact(&mut hello).unwrap();
            let mut methods = vec![0; usize::from(hello[1])];
            stream.read_exact(&mut methods).unwrap();
            if user.is_empty() {
                stream.write_all(&[5, 0]).unwrap();
            } else {
                assert!(methods.contains(&2));
                stream.write_all(&[5, 2]).unwrap();
                let mut head = [0; 2];
                stream.read_exact(&mut head).unwrap();
                let mut name = vec![0; usize::from(head[1])];
                stream.read_exact(&mut name).unwrap();
                let mut len = [0; 1];
                stream.read_exact(&mut len).unwrap();
                let mut pass = vec![0; usize::from(len[0])];
                stream.read_exact(&mut pass).unwrap();
                let ok = name == user.as_bytes() && pass == b"secret";
                stream.write_all(&[1, if ok { 0 } else { 1 }]).unwrap();
                if !ok {
                    return;
                }
            }
            let mut request = [0; 5];
            stream.read_exact(&mut request).unwrap();
            assert_eq!(&request[..4], &[5, 1, 0, 3]);
            let mut name = vec![0; usize::from(request[4]) + 2];
            stream.read_exact(&mut name).unwrap();
            assert_eq!(&name[..name.len() - 2], b"example.com");
            stream.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).unwrap();
            let mut line = [0; 4];
            stream.read_exact(&mut line).unwrap();
            stream.write_all(&line).unwrap();
        });
        address
    }

    #[test]
    fn socks5_signs_in_and_connects_by_name() {
        let server = socks5_server("me");
        let mut stream = open(
            &upstream(ProxyScheme::Socks5, server, "me"),
            "example.com",
            443,
        )
        .unwrap();
        stream.write_all(b"ping").unwrap();
        let mut echo = [0; 4];
        stream.read_exact(&mut echo).unwrap();
        assert_eq!(&echo, b"ping");
    }

    #[test]
    fn socks5_reports_a_wrong_password() {
        let server = socks5_server("someone-else");
        let error = open(
            &upstream(ProxyScheme::Socks5, server, "me"),
            "example.com",
            443,
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("username or password"),
            "{error}"
        );
    }

    #[test]
    fn http_connect_sends_credentials() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = listener.local_addr().unwrap();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let (head, _) = read_head(&mut stream).unwrap();
            assert!(head.starts_with("CONNECT example.com:443 HTTP/1.1\r\n"));
            assert!(head.contains(&format!(
                "Proxy-Authorization: Basic {}",
                base64(b"me:secret")
            )));
            stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
        });
        open(
            &upstream(ProxyScheme::Http, server, "me"),
            "example.com",
            443,
        )
        .unwrap();
    }

    #[test]
    fn the_relay_serves_connect_through_the_upstream() {
        let server = socks5_server("");
        let relay = Relay::start(upstream(ProxyScheme::Socks5, server, "")).unwrap();
        let mut client = TcpStream::connect(relay.address()).unwrap();
        client
            .write_all(b"CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\n\r\n")
            .unwrap();
        let mut answer = [0; 39];
        client.read_exact(&mut answer).unwrap();
        assert!(answer.starts_with(b"HTTP/1.1 200"));
        client.write_all(b"ping").unwrap();
        let mut echo = [0; 4];
        client.read_exact(&mut echo).unwrap();
        assert_eq!(&echo, b"ping");
        assert!(relay.address().ip().is_loopback());
    }
}
