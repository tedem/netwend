//! A local HTTP proxy that applies a DPI strategy to the connections sent
//! through it. It needs no drivers and no special privileges, and in exchange
//! it only sees what an app chooses to send through a proxy: TCP, no UDP.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::adapter::{NetworkAdapter, Policy};
use crate::error::{Error, Result};
use crate::mode::Mode;
use crate::net;
use crate::strategy::{self, Strategy};
use crate::tunnel::Exit;
use crate::warp::{Scope, Warp};

pub(crate) const HEAD_LIMIT: usize = 16 * 1024;
/// A TLS record is at most 16 KiB of payload plus its header.
const HELLO_LIMIT: usize = 5 + 16 * 1024;
pub(crate) const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
pub(crate) const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a tunnel one side has closed may stay silent.
const HALF_CLOSED_IDLE: Duration = Duration::from_secs(120);
/// How often a silent direction looks whether the other one has failed.
/// Only Windows needs it: Shutting a socket down doesn't wake a read that
/// already waits on it there.
const FAILURE_CHECK: Duration = Duration::from_secs(5);
/// How long one side may take nothing at all while the other has bytes for
/// it. A slow transfer keeps taking some and is never cut; a side that has
/// stopped reading for this long isn't coming back.
const WRITE_STALL: Duration = Duration::from_secs(300);
/// How long stopping tries to wake an accept loop before leaving it to end
/// by itself.
const STOP_WAIT: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct ProxyAdapter {
    running: Option<Listening>,
    /// Handles WARP profiles; without it they are refused.
    warp: Option<Warp>,
    /// WARP's own local proxy, while it runs for chosen apps.
    warp_proxy: Option<SocketAddr>,
}

struct Listening {
    /// The address the policy asked for; differs from `bound` for port 0.
    requested: SocketAddr,
    bound: SocketAddr,
    shared: Arc<Shared>,
    accept_loop: JoinHandle<()>,
}

struct Shared {
    stop: AtomicBool,
    strategy: Mutex<Strategy>,
    /// What [`Strategy::Auto`] found out so far.
    learned: Learned,
    /// Print one line per connection step to stderr. Hosts only, never paths.
    trace: bool,
}

/// Set this environment variable to see what each connection does.
pub const TRACE_ENV: &str = "NETWEND_TRACE";

macro_rules! trace {
    ($shared:expr, $($arg:tt)*) => {
        if $shared.trace {
            eprintln!("[proxy] {}", format_args!($($arg)*));
        }
    };
}

impl ProxyAdapter {
    /// A proxy adapter that refuses WARP profiles.
    pub fn new() -> Self {
        Self::default()
    }

    /// A proxy adapter that also runs WARP profiles.
    pub fn with_warp(warp: Warp) -> Self {
        ProxyAdapter {
            running: None,
            warp: Some(warp),
            warp_proxy: None,
        }
    }

    /// Puts WARP back as Netwend found it, if Netwend changed it.
    fn release_warp(&self) -> Result<()> {
        if let Some(warp) = &self.warp
            && warp.has_pending_restore()
        {
            warp.turn_off().map_err(Error::Adapter)?;
        }
        Ok(())
    }

    /// What the user should hear about the last stop, such as a record of
    /// what to put back that couldn't be read. Empties the list.
    pub fn take_warnings(&self) -> Vec<String> {
        self.warp
            .as_ref()
            .map(Warp::take_warnings)
            .unwrap_or_default()
    }

    /// Binds the address `policy` asks for, unless the proxy already
    /// listens there. Nothing that runs changes yet.
    fn prepare_proxy(&self, policy: &Policy) -> Result<Option<(TcpListener, SocketAddr)>> {
        if let Some(listening) = &self.running
            && listening.requested == policy.proxy_listen
        {
            return Ok(None);
        }
        let listener = TcpListener::bind(policy.proxy_listen).map_err(|error| {
            Error::Adapter(format!("can't listen on {}: {error}", policy.proxy_listen))
        })?;
        let bound = listener
            .local_addr()
            .map_err(|error| Error::Adapter(error.to_string()))?;
        Ok(Some((listener, bound)))
    }

    /// Runs the proxy with this computer's proxy settings pointed at it.
    /// What another route changed goes back once they are.
    fn carry_everything(&mut self, policy: &Policy) -> Result<()> {
        let prepared = self.prepare_proxy(policy)?;
        let address = prepared
            .as_ref()
            .map(|(_, bound)| *bound)
            .or(self.running.as_ref().map(|listening| listening.bound));
        let (Some(warp), Some(address)) = (&self.warp, address) else {
            return Err(Error::Unsupported(
                "this computer's proxy settings can't be changed here".into(),
            ));
        };
        // Connections wait at the bound address until it is served.
        warp.turn_on_proxy(address).map_err(Error::Adapter)?;
        if let Err(error) = self.commit_proxy(policy, prepared) {
            // Nothing serves the address: The settings mustn't stay on it.
            let _ = self.release_warp();
            return Err(error);
        }
        self.warp_proxy = None;
        Ok(())
    }

    /// Starts serving what [`Self::prepare_proxy`] bound, or gives the
    /// running proxy the policy's strategy.
    fn commit_proxy(
        &mut self,
        policy: &Policy,
        prepared: Option<(TcpListener, SocketAddr)>,
    ) -> Result<()> {
        let Some((listener, bound)) = prepared else {
            if let Some(listening) = &self.running {
                *listening.shared.strategy.lock().unwrap() = policy.strategy;
            }
            return Ok(());
        };
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            strategy: Mutex::new(policy.strategy),
            learned: Learned::default(),
            trace: std::env::var_os(TRACE_ENV).is_some(),
        });
        let accept_loop = thread::Builder::new()
            .spawn({
                let shared = Arc::clone(&shared);
                move || accept(&listener, &shared)
            })
            .map_err(|error| Error::Adapter(format!("can't start the proxy: {error}")))?;
        let previous = self.running.replace(Listening {
            requested: policy.proxy_listen,
            bound,
            shared,
            accept_loop,
        });
        if let Some(previous) = previous {
            previous.shut_down();
        }
        Ok(())
    }
}

impl NetworkAdapter for ProxyAdapter {
    fn name(&self) -> &'static str {
        "proxy"
    }

    fn apply(&mut self, policy: &Policy) -> Result<()> {
        match policy.mode {
            Mode::Direct => return self.clear(),
            // In application mode the proxy runs as in global mode; the app
            // launcher points only the listed apps at it.
            Mode::Global | Mode::Application => {}
            Mode::RuleBased => {
                return Err(Error::Unsupported(
                    "rule-based mode isn't available yet: the proxy can't match rules. \
                     Use a profile with apps instead"
                        .into(),
                ));
            }
        }

        let apps = policy.mode == Mode::Application;
        // The user's own way out carries a WARP profile's chosen apps in
        // place of WARP.
        if policy.tunnel || (policy.warp && apps && policy.exit != Exit::Warp) {
            let warp = self
                .warp
                .as_ref()
                .ok_or_else(|| Error::Unsupported("Netwend Tunnel isn't available here".into()))?;
            let address = if apps {
                warp.turn_on_tunnel_for_apps(&policy.exit)
            } else {
                warp.turn_on_tunnel(&policy.exit)
            }
            .map_err(Error::Adapter)?;
            self.warp_proxy = Some(address);
            if let Some(listening) = self.running.take() {
                listening.shut_down();
            }
            return Ok(());
        }

        if policy.warp {
            let warp = self
                .warp
                .as_ref()
                .ok_or_else(|| Error::Unsupported("WARP profiles aren't available here".into()))?;
            let scope = if apps { Scope::Apps } else { Scope::All };
            warp.turn_on_for(scope).map_err(Error::Adapter)?;
            self.warp_proxy = (scope == Scope::Apps).then(|| warp.proxy_address());
            // WARP carries the traffic now; Netwend's proxy has nothing to do.
            if let Some(listening) = self.running.take() {
                listening.shut_down();
            }
            return Ok(());
        }

        if policy.system {
            return self.carry_everything(policy);
        }

        // The new address is bound first and WARP let go second, and only
        // then does the proxy switch: A failure at either step leaves what
        // runs exactly as it was.
        let prepared = self.prepare_proxy(policy)?;
        self.release_warp()?;
        self.commit_proxy(policy, prepared)?;
        self.warp_proxy = None;
        Ok(())
    }

    fn clear(&mut self) -> Result<()> {
        // WARP first: When it can't be put back, the proxy keeps running,
        // so what the engine reports as running still is.
        self.release_warp()?;
        if let Some(listening) = self.running.take() {
            listening.shut_down();
        }
        self.warp_proxy = None;
        Ok(())
    }

    /// Netwend's proxy, or WARP's while it runs for chosen apps.
    fn listening(&self) -> Option<SocketAddr> {
        self.running
            .as_ref()
            .map(|listening| listening.bound)
            .or(self.warp_proxy)
    }
}

impl Drop for ProxyAdapter {
    /// Closes the proxy with the process. WARP is left as it is: it outlives
    /// Netwend until a stop turns it off.
    fn drop(&mut self) {
        if let Some(listening) = self.running.take() {
            listening.shut_down();
        }
    }
}

impl Listening {
    /// Stops accepting connections. Tunnels already open run until either
    /// side closes them.
    fn shut_down(self) {
        stop_accepting(self.bound, &self.shared.stop, self.accept_loop);
    }
}

/// Ends the accept loop that listens on `bound`. The loop is blocked
/// waiting, so a connection wakes it up. Should none get through, such as
/// when the system is out of file descriptors, the loop is left to end at
/// the next connection it accepts rather than waited for: Stopping never
/// hangs.
pub(crate) fn stop_accepting(bound: SocketAddr, stop: &AtomicBool, accept_loop: JoinHandle<()>) {
    stop.store(true, Ordering::SeqCst);
    let started = Instant::now();
    while !accept_loop.is_finished() && started.elapsed() < STOP_WAIT {
        let _ = TcpStream::connect_timeout(&bound, Duration::from_millis(200));
        thread::sleep(Duration::from_millis(5));
    }
    if accept_loop.is_finished() {
        let _ = accept_loop.join();
    }
}

fn accept(listener: &TcpListener, shared: &Arc<Shared>) {
    accept_each(listener, &shared.stop, |client| {
        let shared = Arc::clone(shared);
        move || {
            // A failed connection only concerns that one client.
            let _ = serve(client, &shared);
        }
    });
}

/// How long accepting rests when the system has no room for a connection.
const NO_ROOM_REST: Duration = Duration::from_millis(100);

/// Gives each connection to `listener` a thread that runs what `serve`
/// makes of it, until `stop` is set. When the system is out of file
/// descriptors or threads, the connection is dropped and accepting rests,
/// so it neither spins nor ends: It carries on once there is room again.
pub(crate) fn accept_each<F, S>(listener: &TcpListener, stop: &AtomicBool, serve: F)
where
    F: Fn(TcpStream) -> S,
    S: FnOnce() + Send + 'static,
{
    for client in listener.incoming() {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let started = client.and_then(|client| thread::Builder::new().spawn(serve(client)));
        if started.is_err() {
            thread::sleep(NO_ROOM_REST);
        }
    }
}

fn serve(mut client: TcpStream, shared: &Shared) -> io::Result<()> {
    client.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    let (head, rest) = match read_head(&mut client) {
        Ok(read) => read,
        Err(error) => {
            trace!(shared, "no request head: {error}");
            return Err(error);
        }
    };
    let Some(request) = Request::parse(&head) else {
        trace!(shared, "bad request: {:?}", head.lines().next());
        return respond(&mut client, "400 Bad Request");
    };
    let target = format!("{}:{}", request.host, request.port);
    let started = Instant::now();
    let mut upstream = match net::connect(&request.host, request.port, CONNECT_TIMEOUT) {
        Ok(upstream) => upstream,
        Err(error) => {
            trace!(shared, "{target}: can't connect: {error}");
            return respond(&mut client, "502 Bad Gateway");
        }
    };
    // Each write must leave as its own segment, or the split is undone.
    upstream.set_nodelay(true)?;

    if request.tunnel {
        client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")?;
        // Only a client that speaks first can send a ClientHello. In SSH,
        // SMTP and the like the server does, and the client waits for it.
        if rest.is_empty() && !client_speaks_first(&client, &upstream)? {
            trace!(shared, "{target}: the client didn't speak first");
        } else {
            let first = match read_first_record(&mut client, rest) {
                Ok(first) => first,
                Err(error) => {
                    trace!(
                        shared,
                        "{target}: client sent nothing after CONNECT: {error}"
                    );
                    return Err(error);
                }
            };
            let strategy = *shared.strategy.lock().unwrap();
            if strategy == Strategy::Auto && strategy::is_client_hello(&first) {
                let opened = open_somehow(upstream, &request, &first, shared)?;
                return finish(client, opened, shared, &target, started);
            }
            let pieces = strategy::pieces(strategy, &first);
            trace!(
                shared,
                "{target}: first {} bytes, client hello: {}, offers TLS 1.3: {}, server name found: {}, sent as {:?}",
                first.len(),
                strategy::is_client_hello(&first),
                strategy::offers_tls13(&first),
                strategy::sni_range(&first).is_some(),
                pieces
                    .iter()
                    .map(|piece| piece.bytes.len())
                    .collect::<Vec<_>>()
            );
            net::send_pieces(&mut upstream, &pieces)?;
        }
    } else {
        trace!(shared, "{target}: plain HTTP");
        upstream.write_all(request.forwarded_head.as_bytes())?;
        upstream.write_all(&rest)?;
    }

    finish(client, upstream, shared, &target, started)
}

/// Relays the rest of a connection whose beginning has been sent.
fn finish(
    client: TcpStream,
    upstream: TcpStream,
    shared: &Shared,
    target: &str,
    started: Instant,
) -> io::Result<()> {
    client.set_read_timeout(None)?;
    let (sent, received) = tunnel(client, upstream)?;
    trace!(
        shared,
        "{target}: closed after {:.1}s, {sent} bytes out, {received} bytes in",
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

/// How long a server gets to say something after the ClientHello. Every
/// working one answers within a round trip or two; equipment that filters
/// may swallow the connection without a word.
const ANSWER_WAIT: Duration = Duration::from_secs(4);
/// How long looking for a way through may take before the client is told.
const SEARCH_LIMIT: Duration = Duration::from_secs(20);
/// How long a host that answered none of the ways is left alone: Its
/// connections go out unchanged, without a search each time.
const REST: Duration = Duration::from_secs(60);
/// How many hosts are remembered.
const LEARNED_LIMIT: usize = 4096;

/// Which strategy opened which host, for [`Strategy::Auto`]. Kept in memory
/// only: It says which sites were visited, and another network may need
/// another strategy.
#[derive(Default)]
struct Learned {
    /// Hosts that needed a strategy, and the one that worked.
    hosts: Mutex<HashMap<String, Strategy>>,
    /// The one that worked last, whatever the host: The same equipment
    /// likely filters the next host too.
    last: Mutex<Option<Strategy>>,
    /// Hosts that answered none of the ways, and when.
    silent: Mutex<HashMap<String, Instant>>,
}

impl Learned {
    /// The ways to try for `host`, the likeliest first. `None` sends the
    /// ClientHello unchanged; it comes first unless the host is known to
    /// need more, so what isn't filtered is never touched.
    fn ways(&self, host: &str) -> Vec<Option<Strategy>> {
        let known = self.hosts.lock().unwrap().get(host).copied();
        let last = *self.last.lock().unwrap();
        let all = Strategy::ALL.into_iter().map(Some);
        let mut ways = Vec::new();
        for way in known
            .map(Some)
            .into_iter()
            .chain([None])
            .chain(last.map(Some))
            .chain(all)
        {
            if !ways.contains(&way) {
                ways.push(way);
            }
        }
        ways
    }

    fn worked(&self, host: &str, way: Option<Strategy>) {
        self.silent.lock().unwrap().remove(host);
        let mut hosts = self.hosts.lock().unwrap();
        let Some(strategy) = way else {
            hosts.remove(host);
            return;
        };
        if hosts.len() >= LEARNED_LIMIT {
            hosts.clear();
        }
        hosts.insert(host.to_owned(), strategy);
        *self.last.lock().unwrap() = Some(strategy);
    }

    /// None of the ways worked for `host`.
    fn give_up(&self, host: &str) {
        self.hosts.lock().unwrap().remove(host);
        let mut silent = self.silent.lock().unwrap();
        silent.retain(|_, since| since.elapsed() < REST);
        if silent.len() < LEARNED_LIMIT {
            silent.insert(host.to_owned(), Instant::now());
        }
    }

    fn resting(&self, host: &str) -> bool {
        let silent = self.silent.lock().unwrap();
        silent.get(host).is_some_and(|since| since.elapsed() < REST)
    }
}

/// Sends `hello` to the server until one way of sending it gets an answer,
/// and returns that connection. `upstream` is a fresh connection for the
/// first try; each further one opens its own. The client notices nothing:
/// It has received no byte yet, and a ClientHello alone changes nothing on
/// a server.
fn open_somehow(
    mut upstream: TcpStream,
    request: &Request,
    hello: &[u8],
    shared: &Shared,
) -> io::Result<TcpStream> {
    let host = format!("{}:{}", request.host.to_ascii_lowercase(), request.port);
    if shared.learned.resting(&host) {
        trace!(
            shared,
            "{host}: nothing worked a moment ago, sent unchanged"
        );
        upstream.write_all(hello)?;
        return Ok(upstream);
    }
    let started = Instant::now();
    let mut fresh = Some(upstream);
    for way in shared.learned.ways(&host) {
        if started.elapsed() >= SEARCH_LIMIT {
            break;
        }
        let name = way.map_or("unchanged", Strategy::name);
        let stream = match fresh.take() {
            Some(stream) => Ok(stream),
            None => net::connect(&request.host, request.port, CONNECT_TIMEOUT)
                .and_then(|stream| stream.set_nodelay(true).map(|()| stream)),
        };
        let answered = stream.and_then(|mut stream| {
            let pieces = strategy::pieces(way.unwrap_or(Strategy::Auto), hello);
            net::send_pieces(&mut stream, &pieces)?;
            let first = first_byte(&stream)?;
            // A server that found the hello broken says so with an alert.
            // Sent unchanged, whatever it says is its own answer.
            if way.is_some() && first != strategy::HANDSHAKE {
                return Err(io::Error::other("the server didn't take it"));
            }
            Ok(stream)
        });
        match answered {
            Ok(stream) => {
                trace!(shared, "{host}: opened, sent {name}");
                shared.learned.worked(&host, way);
                return Ok(stream);
            }
            Err(error) => trace!(shared, "{host}: sent {name}: {error}"),
        }
    }
    shared.learned.give_up(&host);
    Err(io::Error::new(
        io::ErrorKind::ConnectionReset,
        "the server answered none of the ways",
    ))
}

/// Waits for the server's first byte, which stays to be read.
fn first_byte(stream: &TcpStream) -> io::Result<u8> {
    stream.set_read_timeout(Some(ANSWER_WAIT))?;
    let mut byte = [0];
    let read = stream.peek(&mut byte)?;
    stream.set_read_timeout(None)?;
    if read == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(byte[0])
}

/// Reads up to the blank line that ends the request head. Returns the head
/// and whatever arrived after it.
pub(crate) fn read_head(client: &mut TcpStream) -> io::Result<(String, Vec<u8>)> {
    let mut buffer = Vec::new();
    let mut chunk = [0; 2048];
    loop {
        if let Some(end) = buffer.windows(4).position(|window| window == b"\r\n\r\n") {
            let rest = buffer.split_off(end + 4);
            let head = String::from_utf8(buffer)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "request isn't text"))?;
            return Ok((head, rest));
        }
        let read = client.read(&mut chunk)?;
        if read == 0 || buffer.len() + read > HEAD_LIMIT {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "request head is incomplete or too large",
            ));
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
}

/// How long the client alone is listened to at first. One that speaks first
/// nearly always does so at once, and is then heard without delay.
const CLIENT_TURN: Duration = Duration::from_millis(40);
/// How often both sides are looked at after that.
const LOOK_EVERY: Duration = Duration::from_millis(5);

/// Waits until one side of a new tunnel has something to read, and says
/// whether it is the client. Nothing is taken off either connection. A
/// server that speaks first, closes or fails, and a tunnel where nobody has
/// spoken in [`HANDSHAKE_TIMEOUT`], are all left to the relay.
fn client_speaks_first(client: &TcpStream, upstream: &TcpStream) -> io::Result<bool> {
    let waiting = |error: &io::Error| {
        matches!(
            error.kind(),
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
        )
    };
    let started = Instant::now();
    let mut byte = [0];
    client.set_read_timeout(Some(CLIENT_TURN))?;
    let mut heard = client.peek(&mut byte);
    client.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    // From here on both are looked at without waiting: Windows can take
    // half a second over a read that should give up after milliseconds,
    // and the side that isn't being read would go unheard for that long.
    client.set_nonblocking(true)?;
    upstream.set_nonblocking(true)?;
    let client_first = loop {
        match heard {
            Err(error) if waiting(&error) => {}
            Err(error) => break Err(error),
            Ok(_) => break Ok(true),
        }
        match upstream.peek(&mut byte) {
            Err(error) if waiting(&error) => {}
            _ => break Ok(false),
        }
        if started.elapsed() >= HANDSHAKE_TIMEOUT {
            break Ok(false);
        }
        thread::sleep(LOOK_EVERY);
        heard = client.peek(&mut byte);
    };
    client.set_nonblocking(false)?;
    upstream.set_nonblocking(false)?;
    client_first
}

/// Reads the client's first bytes after the tunnel opens. If they start a TLS
/// record, keeps reading until the whole record is here, so the strategy sees
/// the complete ClientHello. Anything else goes on as it came: A client that
/// opens with a few bytes and then waits for the server is never held up, and
/// one that stops in the middle of a record is relayed with what it sent.
fn read_first_record(client: &mut TcpStream, mut buffer: Vec<u8>) -> io::Result<Vec<u8>> {
    let mut chunk = [0; 4096];
    loop {
        let wanted = match strategy::record_len(&buffer) {
            Some(len) if len <= HELLO_LIMIT => len,
            _ if buffer.len() < 5 && may_start_record(&buffer) => 5,
            _ => return Ok(buffer),
        };
        if buffer.len() >= wanted {
            return Ok(buffer);
        }
        let read = match client.read(&mut chunk) {
            Ok(read) => read,
            Err(error) if net::is_timeout(&error) => return Ok(buffer),
            Err(error) => return Err(error),
        };
        if read == 0 {
            return Ok(buffer);
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
}

/// Whether bytes too few to tell could still be the start of a TLS
/// handshake record: `0x16`, then version `0x03`.
fn may_start_record(start: &[u8]) -> bool {
    start.first().is_none_or(|kind| *kind == 0x16) && start.get(1).is_none_or(|major| *major == 3)
}

pub(crate) struct Request {
    pub(crate) host: String,
    pub(crate) port: u16,
    /// `CONNECT`: relay bytes both ways. Otherwise a plain HTTP request.
    pub(crate) tunnel: bool,
    /// A plain HTTP request that asks to change protocol, as `ws://` does.
    pub(crate) upgrade: bool,
    /// For plain HTTP: the head as the origin server expects it.
    pub(crate) forwarded_head: String,
    /// For plain HTTP: the head as another proxy expects it, with the whole
    /// address in its first line.
    pub(crate) absolute_head: String,
}

/// Headers that are meant for the proxy, not for the server behind it. The
/// client's sign-in to a proxy is among them and never travels on.
const HOP_BY_HOP: [&str; 6] = [
    "connection",
    "proxy-connection",
    "proxy-authorization",
    "proxy-authenticate",
    "keep-alive",
    "te",
];

impl Request {
    pub(crate) fn parse(head: &str) -> Option<Self> {
        // Control characters have no place in a request head; a line break
        // on its own would let a client write lines of its own into what
        // Netwend sends on.
        if head
            .chars()
            .any(|char| char.is_control() && !matches!(char, '\r' | '\n' | '\t'))
        {
            return None;
        }
        let mut lines = head.split("\r\n");
        let first = lines.next()?;
        if first.contains(['\r', '\n', '\t']) {
            return None;
        }
        let mut parts = first.split(' ');
        let (method, target, version) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() || method.is_empty() || !version.starts_with("HTTP/") {
            return None;
        }

        if method.eq_ignore_ascii_case("CONNECT") {
            let (host, port) = split_authority(target, None)?;
            return Some(Request {
                host,
                port,
                tunnel: true,
                upgrade: false,
                forwarded_head: String::new(),
                absolute_head: String::new(),
            });
        }

        let scheme = target.get(..7)?;
        if !scheme.eq_ignore_ascii_case("http://") {
            return None;
        }
        let after_scheme = &target[7..];
        let (authority, path) = match after_scheme.find(['/', '?']) {
            Some(at) => after_scheme.split_at(at),
            None => (after_scheme, "/"),
        };
        // `http://host?query` has an empty path.
        let path = if path.starts_with('?') {
            format!("/{path}")
        } else {
            path.to_owned()
        };
        let (host, port) = split_authority(authority, Some(80))?;

        let mut headers: Vec<(&str, &str)> = Vec::new();
        for line in lines.filter(|line| !line.is_empty()) {
            if line.contains(['\r', '\n']) {
                return None;
            }
            // A line that starts with a blank carries on the one before.
            let name = if line.starts_with([' ', '\t']) {
                ""
            } else {
                line.split_once(':')?.0.trim_end()
            };
            headers.push((name, line));
        }
        // `Connection` names what else is for this hop only. A request to
        // change protocol, as `ws://` makes, says so there too, and names
        // the protocol in `Upgrade`: The server refuses it without both.
        let named: Vec<String> = headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("connection"))
            .flat_map(|(_, line)| {
                let value = line.split_once(':').map_or("", |(_, value)| value);
                value.split(',')
            })
            .map(|token| token.trim().to_ascii_lowercase())
            .filter(|token| !token.is_empty())
            .collect();
        let upgrade = named.iter().any(|token| token == "upgrade")
            && headers
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case("upgrade"));
        let for_this_hop = |name: &str| {
            let name = name.to_ascii_lowercase();
            if name == "upgrade" {
                return false;
            }
            HOP_BY_HOP.contains(&name.as_str()) || named.contains(&name)
        };

        // One request per connection keeps this proxy from having to follow
        // a client that reuses the connection for another host.
        let mut rest = String::new();
        let mut dropping = false;
        for (name, line) in &headers {
            if !name.is_empty() {
                dropping = for_this_hop(name);
            }
            if !dropping {
                rest.push_str(line);
                rest.push_str("\r\n");
            }
        }
        rest.push_str(if upgrade {
            "Connection: Upgrade\r\n\r\n"
        } else {
            "Connection: close\r\n\r\n"
        });
        let address = if host.contains(':') {
            format!("[{host}]")
        } else {
            host.clone()
        };
        let address = if port == 80 {
            address
        } else {
            format!("{address}:{port}")
        };
        Some(Request {
            forwarded_head: format!("{method} {path} {version}\r\n{rest}"),
            absolute_head: format!("{method} http://{address}{path} {version}\r\n{rest}"),
            host,
            port,
            tunnel: false,
            upgrade,
        })
    }
}

/// Splits `host:port`, `[v6]:port` or, with a default port, a bare host or
/// IPv6 address.
fn split_authority(authority: &str, default_port: Option<u16>) -> Option<(String, u16)> {
    let authority = authority.rsplit('@').next()?;
    let (host, port) = if let Some(rest) = authority.strip_prefix('[') {
        let (host, after) = rest.split_once(']')?;
        host.parse::<Ipv6Addr>().ok()?;
        match after.strip_prefix(':') {
            Some(port) => (host, port.parse().ok()?),
            None if after.is_empty() => (host, default_port?),
            None => return None,
        }
    } else if authority.matches(':').count() > 1 {
        // An IPv6 address without its brackets: Every colon is its own.
        authority.parse::<Ipv6Addr>().ok()?;
        (authority, default_port?)
    } else {
        match authority.rsplit_once(':') {
            Some((host, port)) => (host, port.parse().ok()?),
            None => (authority, default_port?),
        }
    };
    let odd = |char: char| char.is_whitespace() || char.is_control() || "/\\?#@[]".contains(char);
    (!host.is_empty() && !host.contains(odd)).then(|| (host.to_owned(), port))
}

pub(crate) fn respond(client: &mut TcpStream, status: &str) -> io::Result<()> {
    client.write_all(
        format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes(),
    )
}

/// Relays bytes both ways until both directions have closed. Returns the
/// bytes relayed to the server and to the client.
pub(crate) fn tunnel(client: TcpStream, upstream: TcpStream) -> io::Result<(u64, u64)> {
    tunnel_with(client, upstream, HALF_CLOSED_IDLE, WRITE_STALL)
}

/// How far a tunnel has come to its end.
#[derive(Default)]
struct Ending {
    /// One direction has ended, cleanly or not.
    half_closed: AtomicBool,
    /// One direction has failed, so the other has nothing left to do.
    failed: AtomicBool,
}

/// [`tunnel`], with how long a half-closed tunnel may stay silent, and how
/// long a side may take nothing of what the other sends.
///
/// A side that closes cleanly only ends its own direction: the other may
/// still have bytes to send. It then has `idle` of silence, at least, and
/// twice that at most, before the tunnel closes, so a peer that never closes
/// its end can't hold a thread for good. A direction that fails closes the
/// whole tunnel at once. While both sides are open, silence never ends it;
/// the system asks a silent side now and then whether it is still there
/// ([`net::keep_alive`]), and one that has vanished fails.
fn tunnel_with(
    client: TcpStream,
    upstream: TcpStream,
    idle: Duration,
    stall: Duration,
) -> io::Result<(u64, u64)> {
    let wake = if cfg!(windows) {
        idle.min(FAILURE_CHECK)
    } else {
        idle
    };
    for stream in [&client, &upstream] {
        stream.set_read_timeout(Some(wake))?;
        stream.set_write_timeout(Some(stall))?;
        // Best effort: Without it the tunnel works as it did before.
        let _ = net::keep_alive(stream);
    }
    let ending = Ending::default();
    // Both directions read and write the same two sockets, so neither
    // needs a copy of its own, which would cost two more open files.
    thread::scope(|scope| {
        let outbound = thread::Builder::new()
            .spawn_scoped(scope, || relay_one_way(&client, &upstream, &ending, idle))?;
        let received = relay_one_way(&upstream, &client, &ending, idle);
        let sent = outbound.join().unwrap_or(0);
        Ok((sent, received))
    })
}

/// Copies `from` to `to` until `from` closes or fails, the other direction
/// fails, or `from` stays silent for `idle` after the other direction has
/// ended. Returns the bytes copied.
fn relay_one_way(mut from: &TcpStream, mut to: &TcpStream, ending: &Ending, idle: Duration) -> u64 {
    let mut buffer = [0; 16 * 1024];
    let mut copied = 0;
    // Since when `from` has been silent with the other direction ended.
    let mut silent_since: Option<Instant> = None;
    let clean = loop {
        match from.read(&mut buffer) {
            Ok(0) => break true,
            Ok(read) => {
                // A write that takes nothing for `WRITE_STALL` fails here.
                if to.write_all(&buffer[..read]).is_err() {
                    break false;
                }
                copied += read as u64;
                silent_since = None;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) if net::is_timeout(&error) => {
                if ending.failed.load(Ordering::SeqCst) {
                    break false;
                }
                if ending.half_closed.load(Ordering::SeqCst)
                    && silent_since.get_or_insert_with(Instant::now).elapsed() >= idle
                {
                    break false;
                }
            }
            Err(_) => break false,
        }
    };
    ending.half_closed.store(true, Ordering::SeqCst);
    if clean {
        let _ = to.shutdown(Shutdown::Write);
    } else {
        // Nothing more can cross: wake the other direction instead of
        // leaving it to wait for a peer that may never close. Where this
        // doesn't wake it, it finds `failed` at its next look.
        ending.failed.store(true, Ordering::SeqCst);
        let _ = from.shutdown(Shutdown::Both);
        let _ = to.shutdown(Shutdown::Both);
    }
    copied
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strategy::sample_client_hello;

    fn policy(mode: Mode, strategy: Strategy) -> Policy {
        Policy {
            mode,
            apps: Vec::new(),
            strategy,
            proxy_listen: "127.0.0.1:0".parse().unwrap(),
            warp: false,
            tunnel: false,
            system: false,
            exit: crate::tunnel::Exit::Warp,
        }
    }

    fn started(strategy: Strategy) -> (ProxyAdapter, SocketAddr) {
        let mut adapter = ProxyAdapter::new();
        adapter.apply(&policy(Mode::Global, strategy)).unwrap();
        let address = adapter.listening().unwrap();
        (adapter, address)
    }

    /// An upstream that reads `expect` bytes, then answers "pong".
    fn upstream(expect: usize) -> (SocketAddr, JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let received = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut received = vec![0; expect];
            stream.read_exact(&mut received).unwrap();
            stream.write_all(b"pong").unwrap();
            received
        });
        (address, received)
    }

    fn read_until_blank_line(stream: &mut TcpStream) -> String {
        let mut head = Vec::new();
        let mut byte = [0];
        while !head.ends_with(b"\r\n\r\n") {
            stream.read_exact(&mut byte).unwrap();
            head.push(byte[0]);
        }
        String::from_utf8(head).unwrap()
    }

    #[test]
    fn connect_tunnel_delivers_the_hello_intact_and_relays_the_answer() {
        let hello = sample_client_hello("blocked.example.com");
        let (target, received) = upstream(hello.len());
        let (_adapter, proxy) = started(Strategy::SplitSni);

        let mut client = TcpStream::connect(proxy).unwrap();
        write!(
            client,
            "CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n"
        )
        .unwrap();
        assert!(read_until_blank_line(&mut client).starts_with("HTTP/1.1 200"));

        client.write_all(&hello).unwrap();
        let mut answer = [0; 4];
        client.read_exact(&mut answer).unwrap();
        assert_eq!(&answer, b"pong");
        assert_eq!(received.join().unwrap(), hello);
    }

    #[test]
    fn record_split_reaches_the_server_as_two_records() {
        let hello = sample_client_hello("blocked.example.com");
        // Two records carry one extra five-byte header.
        let (target, received) = upstream(hello.len() + 5);
        let (_adapter, proxy) = started(Strategy::TlsRecordSplit);

        let mut client = TcpStream::connect(proxy).unwrap();
        write!(client, "CONNECT {target} HTTP/1.1\r\n\r\n").unwrap();
        read_until_blank_line(&mut client);
        client.write_all(&hello).unwrap();

        let received = received.join().unwrap();
        let first = strategy::record_len(&received).unwrap();
        let second = strategy::record_len(&received[first..]).unwrap();
        assert_eq!(first + second, received.len());
        let payload = [&received[5..first], &received[first + 5..]].concat();
        assert_eq!(payload, &hello[5..]);
    }

    /// What a server behind a filter does with one connection.
    #[derive(Clone, Copy)]
    enum Act {
        Cut,
        Alert,
        Answer,
    }

    /// A server that does with each connection what `act` makes of its
    /// number, from zero, and of whether the hello came in one record.
    /// Counts the connections.
    fn filtered(
        act: impl Fn(usize, bool) -> Act + Send + 'static,
    ) -> (SocketAddr, Arc<std::sync::atomic::AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = Arc::clone(&count);
        let whole = strategy::record_len(&sample_client_hello("blocked.example.com"));
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let number = seen.fetch_add(1, Ordering::SeqCst);
                let mut header = [0; 5];
                stream.read_exact(&mut header).unwrap();
                let length = usize::from(u16::from_be_bytes([header[3], header[4]])) + 5;
                match act(number, Some(length) == whole) {
                    Act::Cut => {}
                    Act::Alert => stream.write_all(&[0x15, 3, 3, 0, 2, 2, 50]).unwrap(),
                    Act::Answer => stream.write_all(&[strategy::HANDSHAKE, 3, 3]).unwrap(),
                }
                // Read what is left, so closing sends no reset.
                stream.shutdown(Shutdown::Write).unwrap();
                let _ = stream.read_to_end(&mut Vec::new());
            }
        });
        (address, count)
    }

    /// What a client gets back for its hello to `target`.
    fn hello_through(proxy: SocketAddr, target: SocketAddr) -> Vec<u8> {
        let mut client = TcpStream::connect(proxy).unwrap();
        write!(client, "CONNECT {target} HTTP/1.1\r\n\r\n").unwrap();
        read_until_blank_line(&mut client);
        client
            .write_all(&sample_client_hello("blocked.example.com"))
            .unwrap();
        let mut answer = Vec::new();
        let _ = client.read_to_end(&mut answer);
        answer
    }

    #[test]
    fn auto_leaves_alone_what_is_not_filtered() {
        let hello = sample_client_hello("open.example.com");
        let (target, received) = upstream(hello.len());
        let (_adapter, proxy) = started(Strategy::Auto);
        let mut client = TcpStream::connect(proxy).unwrap();
        write!(client, "CONNECT {target} HTTP/1.1\r\n\r\n").unwrap();
        read_until_blank_line(&mut client);
        client.write_all(&hello).unwrap();
        let mut answer = [0; 4];
        client.read_exact(&mut answer).unwrap();
        assert_eq!(&answer, b"pong");
        assert_eq!(received.join().unwrap(), hello);
    }

    #[test]
    fn auto_finds_a_way_unnoticed_and_remembers_it() {
        let (target, count) = filtered(|_, whole| if whole { Act::Cut } else { Act::Answer });
        let (_adapter, proxy) = started(Strategy::Auto);
        assert_eq!(hello_through(proxy, target), [0x16, 3, 3]);
        assert_eq!(count.load(Ordering::SeqCst), 2);
        // The second connection goes the way that worked at once.
        assert_eq!(hello_through(proxy, target), [0x16, 3, 3]);
        assert_eq!(count.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn auto_goes_on_when_the_server_refuses_a_reshaped_hello() {
        let (target, count) = filtered(|number, _| match number {
            0 => Act::Cut,
            1 => Act::Alert,
            _ => Act::Answer,
        });
        let (_adapter, proxy) = started(Strategy::Auto);
        assert_eq!(hello_through(proxy, target), [0x16, 3, 3]);
        assert_eq!(count.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn auto_passes_on_what_a_server_says_to_an_unchanged_hello() {
        let (target, count) = filtered(|_, _| Act::Alert);
        let (_adapter, proxy) = started(Strategy::Auto);
        assert_eq!(hello_through(proxy, target)[0], 0x15);
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn auto_searches_once_for_a_host_that_never_answers() {
        let (target, count) = filtered(|_, _| Act::Cut);
        let (_adapter, proxy) = started(Strategy::Auto);
        assert!(hello_through(proxy, target).is_empty());
        let searched = Strategy::ALL.len() + 1;
        assert_eq!(count.load(Ordering::SeqCst), searched);
        assert!(hello_through(proxy, target).is_empty());
        assert_eq!(count.load(Ordering::SeqCst), searched + 1);
    }

    #[test]
    fn what_worked_comes_first_only_where_it_is_needed() {
        let learned = Learned::default();
        learned.worked("a:443", Some(Strategy::SplitUrgent));
        assert_eq!(
            learned.ways("a:443")[..2],
            [Some(Strategy::SplitUrgent), None]
        );
        let elsewhere = learned.ways("b:443");
        assert_eq!(elsewhere[..2], [None, Some(Strategy::SplitUrgent)]);
        assert_eq!(elsewhere.len(), Strategy::ALL.len() + 1);
        // Another network, without a filter.
        learned.worked("a:443", None);
        assert_eq!(learned.ways("a:443")[0], None);
    }

    /// A no-tunnel policy, with stand-ins for the system's tools.
    #[cfg(unix)]
    fn system_policy() -> Policy {
        Policy {
            system: true,
            ..policy(Mode::Global, Strategy::Auto)
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_route_without_a_tunnel_points_the_system_at_the_proxy_and_puts_it_back() {
        let dir = tempfile::tempdir().unwrap();
        let web = dir.path().join("state/Wi-Fi.web");
        let mut adapter = ProxyAdapter::with_warp(Warp::with_stand_ins(dir.path(), false));
        let before = std::fs::read_to_string(&web).unwrap();
        adapter.apply(&system_policy()).unwrap();
        let address = adapter.listening().unwrap();
        let pointed = format!("Yes 127.0.0.1 {}", address.port());
        assert_eq!(std::fs::read_to_string(&web).unwrap().trim(), pointed);
        TcpStream::connect(address).unwrap();

        // The plain proxy keeps running, and the settings go back.
        adapter
            .apply(&policy(Mode::Global, Strategy::Auto))
            .unwrap();
        assert!(std::fs::read_to_string(&web).unwrap().starts_with("No"));
        assert_eq!(adapter.listening(), Some(address));

        adapter.apply(&system_policy()).unwrap();
        assert_eq!(std::fs::read_to_string(&web).unwrap().trim(), pointed);
        adapter.clear().unwrap();
        assert_eq!(std::fs::read_to_string(&web).unwrap(), before);
        assert_eq!(adapter.listening(), None);
    }

    #[cfg(unix)]
    #[test]
    fn the_tunnel_for_chosen_apps_leaves_the_system_proxy_alone() {
        // The user's own proxy: It says yes to every request.
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        thread::spawn(move || {
            for mut client in server.incoming().flatten() {
                read_until_blank_line(&mut client);
                let _ = client.write_all(b"HTTP/1.1 200 OK\r\n\r\n");
            }
        });
        let dir = tempfile::tempdir().unwrap();
        let web = dir.path().join("state/Wi-Fi.web");
        let mut adapter = ProxyAdapter::with_warp(Warp::with_stand_ins(dir.path(), false));
        let before = std::fs::read_to_string(&web).unwrap();
        // The whole internet went through Netwend before.
        adapter.apply(&system_policy()).unwrap();
        assert_ne!(std::fs::read_to_string(&web).unwrap(), before);
        adapter
            .apply(&Policy {
                tunnel: true,
                exit: Exit::Proxy(crate::tunnel::OwnProxy {
                    scheme: crate::tunnel::ProxyScheme::Http,
                    server: address.to_string(),
                    username: String::new(),
                    password: String::new(),
                }),
                ..policy(Mode::Application, Strategy::Auto)
            })
            .unwrap();
        assert!(adapter.listening().is_some());
        assert_eq!(std::fs::read_to_string(&web).unwrap(), before);
        adapter.clear().unwrap();
        assert_eq!(adapter.listening(), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_system_that_refuses_its_proxy_leaves_nothing_running() {
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp::with_stand_ins(dir.path(), true);
        let mut adapter = ProxyAdapter::with_warp(warp);
        assert!(adapter.apply(&system_policy()).is_err());
        assert_eq!(adapter.listening(), None);
        assert!(!Warp::with_stand_ins(dir.path(), true).tunnels_everything());
    }

    #[test]
    fn plain_http_is_forwarded_in_origin_form() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let target = listener.local_addr().unwrap();
        let origin = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let head = read_until_blank_line(&mut stream);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi")
                .unwrap();
            head
        });
        let (_adapter, proxy) = started(Strategy::SplitSni);

        let mut client = TcpStream::connect(proxy).unwrap();
        write!(
            client,
            "GET http://{target}/page?x=1 HTTP/1.1\r\nHost: {target}\r\nProxy-Connection: keep-alive\r\n\r\n"
        )
        .unwrap();
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        assert!(response.ends_with("hi"), "{response}");

        let head = origin.join().unwrap();
        assert!(head.starts_with("GET /page?x=1 HTTP/1.1\r\n"), "{head}");
        assert!(head.contains("Connection: close\r\n"), "{head}");
        assert!(!head.to_lowercase().contains("proxy-connection"), "{head}");
    }

    #[test]
    fn a_plain_websocket_is_upgraded_and_carried_both_ways() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let target = listener.local_addr().unwrap();
        let origin = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let head = read_until_blank_line(&mut stream);
            stream
                .write_all(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n")
                .unwrap();
            // After the upgrade both sides speak as they like.
            let mut frame = [0u8; 4];
            stream.read_exact(&mut frame).unwrap();
            stream.write_all(b"pong").unwrap();
            (head, frame)
        });
        let (_adapter, proxy) = started(Strategy::SplitSni);

        let mut client = TcpStream::connect(proxy).unwrap();
        write!(
            client,
            "GET http://{target}/chat HTTP/1.1\r\nHost: {target}\r\nUpgrade: websocket\r\nConnection: keep-alive, Upgrade\r\nSec-WebSocket-Key: x\r\n\r\n"
        )
        .unwrap();
        let answer = read_until_blank_line(&mut client);
        assert!(answer.starts_with("HTTP/1.1 101"), "{answer}");
        client.write_all(b"ping").unwrap();
        let mut reply = [0u8; 4];
        client.read_exact(&mut reply).unwrap();
        assert_eq!(&reply, b"pong");

        let (head, frame) = origin.join().unwrap();
        assert_eq!(&frame, b"ping");
        assert!(head.contains("Upgrade: websocket\r\n"), "{head}");
        assert!(head.contains("Connection: Upgrade\r\n"), "{head}");
        assert!(!head.contains("Connection: close"), "{head}");
    }

    #[test]
    fn a_connection_header_alone_does_not_ask_for_an_upgrade() {
        let request = Request::parse(
            "GET http://example.com/ HTTP/1.1\r\nHost: example.com\r\nConnection: Upgrade\r\n\r\n",
        )
        .unwrap();
        assert!(
            request
                .forwarded_head
                .ends_with("Connection: close\r\n\r\n")
        );
    }

    #[test]
    fn unreachable_target_gets_502() {
        let closed = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let (_adapter, proxy) = started(Strategy::SplitSni);

        let mut client = TcpStream::connect(proxy).unwrap();
        write!(client, "CONNECT {closed} HTTP/1.1\r\n\r\n").unwrap();
        assert!(read_until_blank_line(&mut client).starts_with("HTTP/1.1 502"));
    }

    #[cfg(unix)]
    #[test]
    fn a_warp_profile_closes_the_proxy_and_a_stop_turns_warp_off() {
        let dir = tempfile::tempdir().unwrap();
        let cli = crate::warp::tests::fake_cli(dir.path(), "dot");
        let mut adapter = ProxyAdapter::with_warp(Warp::with_cli(cli, dir.path()));
        adapter
            .apply(&policy(Mode::Global, Strategy::TlsRecordSplit))
            .unwrap();
        let proxy = adapter.listening().unwrap();

        let mut warp = policy(Mode::Global, Strategy::TlsRecordSplit);
        warp.warp = true;
        adapter.apply(&warp).unwrap();
        assert_eq!(adapter.listening(), None);
        assert_not_proxying(proxy);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("mode")).unwrap(),
            "warp+doh"
        );

        adapter.clear().unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.path().join("mode")).unwrap(),
            "dot"
        );
        assert_eq!(
            std::fs::read_to_string(dir.path().join("state")).unwrap(),
            "Disconnected"
        );
    }

    /// Two connected sockets.
    fn pair() -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        (near, listener.accept().unwrap().0)
    }

    #[test]
    fn a_client_that_never_closes_does_not_hold_a_closed_tunnel() {
        let (mut app, client) = pair();
        let (upstream, server) = pair();
        let idle = Duration::from_millis(100);
        let relayed = thread::spawn(move || tunnel_with(client, upstream, idle, WRITE_STALL));

        // Silence alone ends nothing while both sides are open.
        thread::sleep(idle * 3);
        app.write_all(b"ping").unwrap();
        let mut server = server;
        let mut ping = [0; 4];
        server.read_exact(&mut ping).unwrap();
        assert_eq!(&ping, b"ping");

        // The server closes; the app keeps its end open and says nothing.
        drop(server);
        let started = Instant::now();
        assert_eq!(relayed.join().unwrap().unwrap(), (4, 0));
        assert!(started.elapsed() < Duration::from_secs(5));
        app.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        assert_eq!(app.read(&mut ping).unwrap(), 0, "the app sees the close");
    }

    #[test]
    fn a_half_closed_tunnel_still_carries_the_answer() {
        let (mut app, client) = pair();
        let (upstream, mut server) = pair();
        let relayed = thread::spawn(move || {
            tunnel_with(client, upstream, Duration::from_secs(5), WRITE_STALL)
        });

        // The app sends its request and closes its sending side.
        app.write_all(b"request").unwrap();
        app.shutdown(Shutdown::Write).unwrap();
        let mut request = Vec::new();
        server.read_to_end(&mut request).unwrap();
        assert_eq!(request, b"request");
        server.write_all(b"answer").unwrap();
        drop(server);

        let mut answer = Vec::new();
        app.read_to_end(&mut answer).unwrap();
        assert_eq!(answer, b"answer");
        assert_eq!(relayed.join().unwrap().unwrap(), (7, 6));
    }

    #[test]
    fn a_server_that_speaks_first_is_heard_at_once() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let target = listener.local_addr().unwrap();
        let received = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.write_all(b"220 ready\r\n").unwrap();
            let mut received = [0; 6];
            stream.read_exact(&mut received).unwrap();
            received
        });
        let (_adapter, proxy) = started(Strategy::TlsRecordSplit);

        let mut client = TcpStream::connect(proxy).unwrap();
        write!(
            client,
            "CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n"
        )
        .unwrap();
        assert!(read_until_blank_line(&mut client).starts_with("HTTP/1.1 200"));

        // The client says nothing until it has the server's greeting.
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut greeting = [0; 11];
        client.read_exact(&mut greeting).unwrap();
        assert_eq!(&greeting, b"220 ready\r\n");
        client.write_all(b"EHLO x").unwrap();
        assert_eq!(&received.join().unwrap(), b"EHLO x");
    }

    #[cfg(unix)]
    #[test]
    fn a_stop_that_cannot_put_warp_back_keeps_the_proxy() {
        let dir = tempfile::tempdir().unwrap();
        let cli = crate::warp::tests::fake_cli(dir.path(), "dot");
        let mut adapter = ProxyAdapter::with_warp(Warp::with_cli(cli.clone(), dir.path()));
        adapter
            .apply(&policy(Mode::Global, Strategy::TlsRecordSplit))
            .unwrap();
        let proxy = adapter.listening().unwrap();
        // A change of WARP's still to undo, and a WARP that doesn't answer.
        let record = dir.path().join("warp-restore.json");
        std::fs::write(&record, r#"{"mode":"dot"}"#).unwrap();
        let script = std::fs::read(&cli).unwrap();
        std::fs::write(&cli, "#!/bin/sh\nexit 1\n").unwrap();

        assert!(matches!(adapter.clear(), Err(Error::Adapter(_))));
        assert_eq!(adapter.listening(), Some(proxy));
        assert!(TcpStream::connect(proxy).is_ok());
        assert!(record.exists());

        // Once WARP answers again, the same stop finishes.
        std::fs::write(&cli, script).unwrap();
        adapter.clear().unwrap();
        assert_eq!(adapter.listening(), None);
        assert!(!record.exists());
    }

    #[cfg(unix)]
    #[test]
    fn dropping_the_adapter_leaves_warp_on() {
        let dir = tempfile::tempdir().unwrap();
        let cli = crate::warp::tests::fake_cli(dir.path(), "dot");
        let mut adapter = ProxyAdapter::with_warp(Warp::with_cli(cli, dir.path()));
        let mut warp = policy(Mode::Global, Strategy::TlsRecordSplit);
        warp.warp = true;
        adapter.apply(&warp).unwrap();
        drop(adapter);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("state")).unwrap(),
            "Connected"
        );
        assert!(dir.path().join("warp-restore.json").exists());
    }

    #[test]
    fn a_warp_profile_is_refused_without_warp_support() {
        let mut adapter = ProxyAdapter::new();
        let mut warp = policy(Mode::Global, Strategy::TlsRecordSplit);
        warp.warp = true;
        assert!(matches!(adapter.apply(&warp), Err(Error::Unsupported(_))));
    }

    #[test]
    fn clear_stops_listening() {
        let (mut adapter, proxy) = started(Strategy::SplitSni);
        adapter.clear().unwrap();
        assert_eq!(adapter.listening(), None);
        assert_not_proxying(proxy);
    }

    /// Nothing proxies on `address` any more. Tests run in parallel and may
    /// bind a freed port at once, so whatever answers there is asked to
    /// proxy rather than counted as ours.
    fn assert_not_proxying(address: SocketAddr) {
        if let Ok(mut client) = TcpStream::connect_timeout(&address, Duration::from_millis(300)) {
            let _ = client.set_read_timeout(Some(Duration::from_millis(300)));
            // A target that accepts, so a live proxy would answer 200.
            let target = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let request = format!("CONNECT {} HTTP/1.1\r\n\r\n", target.local_addr().unwrap());
            let _ = client.write_all(request.as_bytes());
            let mut start = [0u8; 12];
            let read = client.read(&mut start).unwrap_or(0);
            assert_ne!(
                &start[..read],
                b"HTTP/1.1 200",
                "a proxy still answers on {address}"
            );
        }
    }

    #[test]
    fn direct_mode_does_not_listen() {
        let mut adapter = ProxyAdapter::new();
        adapter
            .apply(&policy(Mode::Direct, Strategy::SplitSni))
            .unwrap();
        assert_eq!(adapter.listening(), None);
    }

    #[test]
    fn rule_based_mode_is_refused_and_keeps_the_running_proxy() {
        let (mut adapter, proxy) = started(Strategy::SplitSni);
        let error = adapter
            .apply(&policy(Mode::RuleBased, Strategy::SplitSni))
            .unwrap_err();
        assert!(matches!(error, Error::Unsupported(_)));
        assert_eq!(adapter.listening(), Some(proxy));
    }

    #[test]
    fn application_mode_runs_the_proxy_for_the_listed_apps() {
        let mut adapter = ProxyAdapter::new();
        adapter
            .apply(&policy(Mode::Application, Strategy::SplitSni))
            .unwrap();
        assert!(adapter.listening().is_some());
    }

    #[cfg(unix)]
    #[test]
    fn warp_for_chosen_apps_hands_out_warps_proxy() {
        let dir = tempfile::tempdir().unwrap();
        let cli = crate::warp::tests::fake_cli(dir.path(), "dot");
        let mut adapter = ProxyAdapter::with_warp(Warp::with_cli(cli, dir.path()));
        let mut apps = policy(Mode::Application, Strategy::TlsRecordSplit);
        apps.warp = true;
        adapter.apply(&apps).unwrap();
        assert_eq!(
            adapter.listening(),
            Some("127.0.0.1:40000".parse().unwrap())
        );
        assert_eq!(
            std::fs::read_to_string(dir.path().join("mode")).unwrap(),
            "proxy"
        );

        adapter.clear().unwrap();
        assert_eq!(adapter.listening(), None);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("mode")).unwrap(),
            "dot"
        );
    }

    /// What is meant for the proxy stays with it: the sign-in above all,
    /// and what `Connection` names.
    #[test]
    fn headers_for_the_proxy_are_not_sent_on() {
        let request = Request::parse(
            "GET HTTP://Example.com:8080/a?b HTTP/1.1\r\nHost: example.com\r\nProxy-Authorization: Basic c2VjcmV0\r\nkeep-alive: timeout=5\r\nTE: trailers\r\nConnection: keep-alive, X-Secret\r\nX-Secret: 1\r\n folded\r\nAccept: */*\r\n\r\n",
        )
        .unwrap();
        assert_eq!((request.host.as_str(), request.port), ("Example.com", 8080));
        let head = &request.forwarded_head;
        assert_eq!(
            head,
            "GET /a?b HTTP/1.1\r\nHost: example.com\r\nAccept: */*\r\nConnection: close\r\n\r\n"
        );
        // For another proxy the whole address stays in the first line.
        assert_eq!(
            request.absolute_head,
            "GET http://Example.com:8080/a?b HTTP/1.1\r\nHost: example.com\r\nAccept: */*\r\nConnection: close\r\n\r\n"
        );
        assert!(!request.upgrade);

        let v6 = Request::parse("GET http://[::1]:8080/ HTTP/1.1\r\n\r\n").unwrap();
        assert_eq!((v6.host.as_str(), v6.port), ("::1", 8080));
        assert!(
            v6.absolute_head
                .starts_with("GET http://[::1]:8080/ HTTP/1.1\r\n")
        );
        let plain = Request::parse("GET http://example.com HTTP/1.1\r\n\r\n").unwrap();
        assert!(
            plain
                .absolute_head
                .starts_with("GET http://example.com/ HTTP/1.1\r\n")
        );
    }

    /// A line break or another control character in a request would let a
    /// client write lines of its own into what is sent on.
    #[test]
    fn control_characters_in_a_request_are_refused() {
        for head in [
            "CONNECT exa\nmple.com:443 HTTP/1.1\r\n\r\n",
            "CONNECT example.com:443\rX: 1 HTTP/1.1\r\n\r\n",
            "CONNECT example.com:443 HTTP/1.1\nEvil: 1\r\n\r\n",
            "GET http://example.com/\u{0} HTTP/1.1\r\n\r\n",
            "GET http://example.com/ HTTP/1.1\r\nX: 1\nEvil: 2\r\n\r\n",
            "GET http://example.com/ HTTP/1.1\r\nX: \u{7f}\r\n\r\n",
            "GET http://example.com/a b HTTP/1.1\r\n\r\n",
            "GET http://example.com/ HTTP/1.1\r\nno colon here\r\n\r\n",
            "GET ftp://example.com/ HTTP/1.1\r\n\r\n",
            "GET http://example.com/ SPDY/3\r\n\r\n",
        ] {
            assert!(Request::parse(head).is_none(), "{head:?}");
        }
        // A tab inside a header's value is ordinary.
        assert!(Request::parse("GET http://example.com/ HTTP/1.1\r\nX: a\tb\r\n\r\n").is_some());
        assert!(
            Request::parse("connect example.com:443 HTTP/1.1\r\n\r\n").is_some_and(|r| r.tunnel)
        );
    }

    /// A client that opens with a few bytes and then waits for the server
    /// is carried at once, not held until it gives up.
    #[test]
    fn a_short_opening_that_is_not_tls_goes_on_at_once() {
        let (target, received) = upstream(3);
        let (_adapter, proxy) = started(Strategy::TlsRecordSplit);
        let mut client = TcpStream::connect(proxy).unwrap();
        write!(client, "CONNECT {target} HTTP/1.1\r\n\r\n").unwrap();
        read_until_blank_line(&mut client);
        let started = Instant::now();
        client.write_all(b"hi\n").unwrap();
        let mut answer = [0; 4];
        client.read_exact(&mut answer).unwrap();
        assert_eq!(&answer, b"pong");
        assert_eq!(received.join().unwrap(), b"hi\n");
        assert!(started.elapsed() < HANDSHAKE_TIMEOUT / 3);
    }

    /// The start of a TLS record that never ends is relayed with what
    /// came, once the wait is over, not dropped.
    #[test]
    fn a_record_that_stops_short_is_relayed_as_it_came() {
        let (mut near, mut far) = pair();
        far.set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        near.write_all(&[0x16, 0x03, 0x01]).unwrap();
        assert_eq!(
            read_first_record(&mut far, Vec::new()).unwrap(),
            [0x16, 0x03, 0x01]
        );
        // A whole header that promises more than comes, too.
        near.write_all(&[0x16, 0x03, 0x01, 0x00, 0x20, 1, 2])
            .unwrap();
        let first = read_first_record(&mut far, Vec::new()).unwrap();
        assert_eq!(first, [0x16, 0x03, 0x01, 0x00, 0x20, 1, 2]);
        assert!(may_start_record(&[]) && may_start_record(&[0x16]));
        assert!(!may_start_record(b"hi\n") && !may_start_record(&[0x16, 0x02]));
    }

    /// A stop whose wake-up never reaches the accept loop gives up on it
    /// rather than waiting for good.
    #[test]
    fn stopping_never_waits_for_an_accept_loop_that_does_not_end() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let bound = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        // This loop never accepts, as one the system gave no room would.
        let (hold, held) = std::sync::mpsc::channel::<()>();
        let accept_loop = thread::spawn(move || {
            let _listener = listener;
            let _ = held.recv();
        });
        let started = Instant::now();
        stop_accepting(bound, &stop, accept_loop);
        assert!(stop.load(Ordering::SeqCst));
        assert!(started.elapsed() >= STOP_WAIT);
        assert!(started.elapsed() < STOP_WAIT * 3);
        drop(hold);
    }

    /// Moving from a WARP profile to a plain one while WARP can't be put
    /// back fails, and leaves no proxy of the new profile listening.
    #[cfg(unix)]
    #[test]
    fn a_warp_that_cannot_be_put_back_leaves_no_new_proxy() {
        let dir = tempfile::tempdir().unwrap();
        let cli = crate::warp::tests::fake_cli(dir.path(), "dot");
        let mut adapter = ProxyAdapter::with_warp(Warp::with_cli(cli.clone(), dir.path()));
        let mut warp = policy(Mode::Global, Strategy::TlsRecordSplit);
        warp.warp = true;
        adapter.apply(&warp).unwrap();

        let free = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut plain = policy(Mode::Global, Strategy::TlsRecordSplit);
        plain.proxy_listen = free.local_addr().unwrap();
        drop(free);
        let script = std::fs::read(&cli).unwrap();
        std::fs::write(&cli, "#!/bin/sh\nexit 1\n").unwrap();
        assert!(matches!(adapter.apply(&plain), Err(Error::Adapter(_))));
        assert_eq!(adapter.listening(), None);
        // Nothing of the new profile stayed behind on its address.
        assert_not_proxying(plain.proxy_listen);
        assert!(dir.path().join("warp-restore.json").exists());

        // An address that is taken fails before WARP is touched.
        std::fs::write(&cli, script).unwrap();
        let taken = TcpListener::bind("127.0.0.1:0").unwrap();
        plain.proxy_listen = taken.local_addr().unwrap();
        assert!(adapter.apply(&plain).is_err());
        assert_eq!(
            std::fs::read_to_string(dir.path().join("state")).unwrap(),
            "Connected"
        );
        assert!(dir.path().join("warp-restore.json").exists());

        // With room to listen and a WARP that answers, the move is made.
        plain.proxy_listen = "127.0.0.1:0".parse().unwrap();
        adapter.apply(&plain).unwrap();
        assert!(adapter.listening().is_some());
        assert_eq!(
            std::fs::read_to_string(dir.path().join("mode")).unwrap(),
            "dot"
        );
    }

    /// A side that stops reading doesn't hold the tunnel for good: Once it
    /// has taken nothing for the whole wait, the tunnel closes. One that
    /// reads slowly keeps it.
    #[test]
    fn a_side_that_stops_reading_ends_the_tunnel() {
        let (mut client, client_side) = pair();
        let (upstream_side, server) = pair();
        let stall = Duration::from_millis(400);
        let relay = thread::spawn(move || {
            tunnel_with(client_side, upstream_side, Duration::from_secs(30), stall)
        });
        // The server never reads; the client sends until nothing fits.
        client
            .set_write_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let block = vec![0u8; 64 * 1024];
        let started = Instant::now();
        while client.write_all(&block).is_ok() && started.elapsed() < Duration::from_secs(20) {}
        relay.join().unwrap().unwrap();
        assert!(started.elapsed() < Duration::from_secs(20));
        drop(server);

        // A slow reader takes a little at a time and loses nothing.
        let (mut client, client_side) = pair();
        let (upstream_side, mut server) = pair();
        let relay = thread::spawn(move || {
            tunnel_with(client_side, upstream_side, Duration::from_secs(30), stall)
        });
        let sent = 4 * 1024 * 1024;
        let writer = thread::spawn(move || {
            client.write_all(&vec![1u8; sent]).unwrap();
            client.shutdown(Shutdown::Write).unwrap();
            client
        });
        let mut got = 0;
        let mut chunk = vec![0u8; 256 * 1024];
        loop {
            // Slower than the wait in all, but never silent for it.
            thread::sleep(Duration::from_millis(100));
            match server.read(&mut chunk).unwrap() {
                0 => break,
                read => got += read,
            }
        }
        assert_eq!(got, sent);
        drop(server);
        drop(writer.join().unwrap());
        assert_eq!(relay.join().unwrap().unwrap().0, sent as u64);
    }

    /// Both directions share the two sockets: A tunnel opens no files of
    /// its own, and carries bytes both ways at once.
    #[test]
    fn a_tunnel_carries_both_ways_at_once() {
        let (mut client, client_side) = pair();
        let (upstream_side, mut server) = pair();
        let relay = thread::spawn(move || tunnel(client_side, upstream_side).unwrap());
        let block = vec![7u8; 256 * 1024];
        let writer = thread::spawn({
            let mut server = server.try_clone().unwrap();
            let block = block.clone();
            move || {
                server.write_all(&block).unwrap();
                server.shutdown(Shutdown::Write).unwrap();
            }
        });
        let reader = thread::spawn({
            let mut client = client.try_clone().unwrap();
            move || {
                let mut got = Vec::new();
                client.read_to_end(&mut got).unwrap();
                got.len()
            }
        });
        client.write_all(&block).unwrap();
        client.shutdown(Shutdown::Write).unwrap();
        let mut got = Vec::new();
        server.read_to_end(&mut got).unwrap();
        assert_eq!(got.len(), block.len());
        assert_eq!(reader.join().unwrap(), block.len());
        writer.join().unwrap();
        assert_eq!(
            relay.join().unwrap(),
            (block.len() as u64, block.len() as u64)
        );
    }

    #[test]
    fn authority_forms() {
        assert_eq!(
            split_authority("example.com:443", None),
            Some(("example.com".into(), 443))
        );
        assert_eq!(
            split_authority("[::1]:8443", None),
            Some(("::1".into(), 8443))
        );
        assert_eq!(
            split_authority("example.com", Some(80)),
            Some(("example.com".into(), 80))
        );
        assert_eq!(split_authority("[::1]", Some(80)), Some(("::1".into(), 80)));
        assert_eq!(split_authority("example.com", None), None);
        // An IPv6 address without brackets is all host.
        assert_eq!(split_authority("::1", Some(80)), Some(("::1".into(), 80)));
        assert_eq!(
            split_authority("2001:db8::2", Some(80)),
            Some(("2001:db8::2".into(), 80))
        );
        assert_eq!(split_authority("::1", None), None);
        assert_eq!(split_authority("[::1", Some(80)), None);
        assert_eq!(split_authority("[example.com]:80", None), None);
        assert_eq!(split_authority("a:b:c", Some(80)), None);
        assert_eq!(split_authority("exa mple.com:80", None), None);
        assert_eq!(split_authority(":80", None), None);
    }
}
