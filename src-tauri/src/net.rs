//! Local network play: line-delimited JSON over TCP, plus UDP discovery of a host by game code.

use std::collections::HashSet;
use std::future::Future;
use std::io;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::{mpsc, Semaphore};
use tokio::task::JoinHandle;
use tokio::time::timeout;

use crate::code::GameCode;
use crate::game::Mark;
use crate::session::Snapshot;

pub const TCP_PORT: u16 = 47321;
pub const UDP_PORT: u16 = 47322;
pub const PROTOCOL: u32 = 1;

const PING_EVERY: Duration = Duration::from_secs(3);
const SILENCE_LIMIT: Duration = Duration::from_secs(10);
const CONNECT_LIMIT: Duration = Duration::from_secs(5);
const HANDSHAKE_LIMIT: Duration = Duration::from_secs(5);
const MAX_LINE: usize = 64 * 1024;

/// Distinct wrong codes a hosted game accepts, over TCP and UDP together, before it locks.
pub const MAX_WRONG_CODES: usize = 10;
const MAX_PENDING_GUESTS: usize = 8;

/// A TCP message between host and guest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Msg {
    Hello { v: u32, code: String },
    Welcome { you: Mark },
    Reject { reason: RejectReason },
    Move { board: usize, cell: usize },
    View(Snapshot),
    Rematch,
    Ping,
    Bye,
}

/// Why the host refused a guest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RejectReason {
    Code,
    Version,
    Full,
}

/// A UDP discovery datagram.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Probe {
    Find { v: u32, code: String },
    Here { v: u32 },
}

/// Something that happened on a live connection.
#[derive(Debug)]
pub enum LinkEvent {
    Msg(Msg),
    Closed,
}

/// Something that happened on a hosted game.
#[derive(Debug)]
pub enum HostEvent {
    Joined(Peer),
    Link(LinkEvent),
    /// Too many wrong codes were tried: the game stopped answering anyone.
    Locked,
}

/// Why joining failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinError {
    Unreachable,
    Rejected(RejectReason),
    Protocol,
}

/// Sending side of a live connection. Dropping every clone closes the connection.
#[derive(Clone, Debug)]
pub struct Peer {
    tx: mpsc::UnboundedSender<Msg>,
}

impl Peer {
    /// Queues `msg` for the other side; dropped silently once the connection is gone.
    pub fn send(&self, msg: Msg) {
        let _ = self.tx.send(msg);
    }
}

/// Who may still join a hosted game, shared by its TCP and UDP sides.
struct Gate {
    code: GameCode,
    taken: bool,
    locked: bool,
    wrong: HashSet<GameCode>,
    events: mpsc::UnboundedSender<HostEvent>,
}

/// How a presented code compares with the hosted game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Right,
    Wrong,
    Taken,
    Locked,
}

impl Gate {
    fn new(code: GameCode, events: mpsc::UnboundedSender<HostEvent>) -> Gate {
        Gate {
            code,
            taken: false,
            locked: false,
            wrong: HashSet::new(),
            events,
        }
    }

    /// Compares `given` with the game code. Each distinct wrong code counts once; reaching
    /// [`MAX_WRONG_CODES`] locks the game and reports [`HostEvent::Locked`].
    fn check(&mut self, given: &str) -> Verdict {
        if self.locked {
            return Verdict::Locked;
        }
        if self.taken {
            return Verdict::Taken;
        }
        match GameCode::parse(given) {
            Some(code) if code == self.code => Verdict::Right,
            Some(code) => {
                self.wrong.insert(code);
                if self.wrong.len() >= MAX_WRONG_CODES {
                    self.locked = true;
                    let _ = self.events.send(HostEvent::Locked);
                }
                Verdict::Wrong
            }
            None => Verdict::Wrong,
        }
    }
}

/// Listening sockets of a hosted game; dropping it stops them.
#[derive(Debug)]
pub struct Server {
    pub tcp_port: u16,
    pub udp_port: u16,
    tasks: Vec<JoinHandle<()>>,
}

impl Drop for Server {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

/// Returns this machine's address on the local network: the interface of the default route.
/// No packet is sent.
pub fn local_ipv4() -> Option<Ipv4Addr> {
    let socket = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(8, 8, 8, 8), 80)).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

/// Returns where to send discovery probes: the global broadcast and the /24 broadcast of `own`.
pub fn broadcast_targets(own: Option<Ipv4Addr>) -> Vec<Ipv4Addr> {
    let mut targets = vec![Ipv4Addr::BROADCAST];
    if let Some(ip) = own {
        let [a, b, c, _] = ip.octets();
        targets.push(Ipv4Addr::new(a, b, c, 255));
    }
    targets
}

/// Opens a hosted game: accepts one guest holding `code` over TCP and answers discovery
/// probes over UDP. Port 0 picks a free port. Guests are greeted concurrently, and the game
/// locks after [`MAX_WRONG_CODES`] distinct wrong codes.
///
/// # Errors
/// The bind error when a port stays taken after a short retry for sockets still closing.
pub async fn start_host(
    code: GameCode,
    tcp_port: u16,
    udp_port: u16,
    events: mpsc::UnboundedSender<HostEvent>,
) -> io::Result<Server> {
    let listener = bind_with_retry(|| TcpListener::bind((Ipv4Addr::UNSPECIFIED, tcp_port))).await?;
    let udp = bind_with_retry(|| UdpSocket::bind((Ipv4Addr::UNSPECIFIED, udp_port))).await?;
    let tcp_port = listener.local_addr()?.port();
    let udp_port = udp.local_addr()?.port();
    let gate = Arc::new(Mutex::new(Gate::new(code, events)));
    let tasks = vec![
        tokio::spawn(accept_guests(listener, Arc::clone(&gate))),
        tokio::spawn(answer_probes(udp, gate)),
    ];
    Ok(Server {
        tcp_port,
        udp_port,
        tasks,
    })
}

/// Asks the local network who hosts `code`.
///
/// # Returns
/// The address of the first host that answers within `wait`, or `None`.
pub async fn discover(
    code: GameCode,
    udp_port: u16,
    targets: &[Ipv4Addr],
    wait: Duration,
) -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await.ok()?;
    socket.set_broadcast(true).ok()?;
    let probe = serde_json::to_vec(&Probe::Find {
        v: PROTOCOL,
        code: code.compact(),
    })
    .expect("probe serializes");
    for target in targets {
        let _ = socket.send_to(&probe, (*target, udp_port)).await;
    }
    let mut buf = [0u8; 512];
    timeout(wait, async {
        loop {
            let Ok((len, from)) = socket.recv_from(&mut buf).await else {
                continue;
            };
            let answer = serde_json::from_slice::<Probe>(&buf[..len]);
            if let (Ok(Probe::Here { v: PROTOCOL }), IpAddr::V4(ip)) = (answer, from.ip()) {
                return ip;
            }
        }
    })
    .await
    .ok()
}

/// Connects to the host at `ip` and introduces itself with `code`.
///
/// # Returns
/// The open stream and the symbol assigned by the host.
///
/// # Errors
/// [`JoinError::Unreachable`] when nobody answers in time, [`JoinError::Rejected`] when the
/// host refuses, [`JoinError::Protocol`] on an unexpected answer.
pub async fn connect(
    ip: Ipv4Addr,
    port: u16,
    code: GameCode,
) -> Result<(TcpStream, Mark), JoinError> {
    let mut stream = timeout(CONNECT_LIMIT, TcpStream::connect((ip, port)))
        .await
        .map_err(|_| JoinError::Unreachable)?
        .map_err(|_| JoinError::Unreachable)?;
    let hello = Msg::Hello {
        v: PROTOCOL,
        code: code.compact(),
    };
    write_msg(&mut stream, &hello)
        .await
        .map_err(|_| JoinError::Unreachable)?;
    let line = timeout(HANDSHAKE_LIMIT, read_line(&mut stream))
        .await
        .map_err(|_| JoinError::Protocol)?
        .map_err(|_| JoinError::Unreachable)?;
    match serde_json::from_str::<Msg>(&line) {
        Ok(Msg::Welcome { you }) => Ok((stream, you)),
        Ok(Msg::Reject { reason }) => Err(JoinError::Rejected(reason)),
        _ => Err(JoinError::Protocol),
    }
}

/// Runs a live connection: a writer fed by the returned [`Peer`], a pinger, and a reader that
/// reports every message but pings to `events`, then [`LinkEvent::Closed`] once, on bye, end of
/// stream, error or silence.
pub fn spawn_link(stream: TcpStream, events: mpsc::UnboundedSender<LinkEvent>) -> Peer {
    let (read, mut write) = stream.into_split();
    let (tx, mut rx) = mpsc::unbounded_channel::<Msg>();
    let pinger = tx.downgrade();

    tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            let last = msg == Msg::Bye;
            if write_msg(&mut write, &msg).await.is_err() || last {
                break;
            }
        }
        let _ = write.shutdown().await;
    });

    tokio::spawn(async move {
        let mut tick = tokio::time::interval(PING_EVERY);
        loop {
            tick.tick().await;
            match pinger.upgrade() {
                Some(tx) if tx.send(Msg::Ping).is_ok() => {}
                _ => break,
            }
        }
    });

    tokio::spawn(async move {
        let mut lines = BufReader::new(read).lines();
        while let Ok(Ok(Some(line))) = timeout(SILENCE_LIMIT, lines.next_line()).await {
            match serde_json::from_str::<Msg>(&line) {
                Ok(Msg::Ping) | Err(_) => {}
                Ok(Msg::Bye) => break,
                Ok(msg) => {
                    let _ = events.send(LinkEvent::Msg(msg));
                }
            }
        }
        let _ = events.send(LinkEvent::Closed);
    });

    Peer { tx }
}

async fn bind_with_retry<T, F, Fut>(bind: F) -> io::Result<T>
where
    F: Fn() -> Fut,
    Fut: Future<Output = io::Result<T>>,
{
    let mut attempts = 0;
    loop {
        match bind().await {
            Err(e) if e.kind() == io::ErrorKind::AddrInUse && attempts < 10 => {
                attempts += 1;
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            result => return result,
        }
    }
}

async fn accept_guests(listener: TcpListener, gate: Arc<Mutex<Gate>>) {
    let pending = Arc::new(Semaphore::new(MAX_PENDING_GUESTS));
    while let Ok((stream, _)) = listener.accept().await {
        let Ok(permit) = Arc::clone(&pending).try_acquire_owned() else {
            continue;
        };
        let gate = Arc::clone(&gate);
        tokio::spawn(async move {
            greet_guest(stream, gate).await;
            drop(permit);
        });
    }
}

/// Reads a guest's hello and answers it; a welcomed guest becomes the game's [`Peer`].
async fn greet_guest(mut stream: TcpStream, gate: Arc<Mutex<Gate>>) {
    let Ok(Ok(line)) = timeout(HANDSHAKE_LIMIT, read_line(&mut stream)).await else {
        return;
    };
    let Ok(Msg::Hello { v, code: given }) = serde_json::from_str::<Msg>(&line) else {
        return;
    };
    let answer = if v == PROTOCOL {
        let mut gate = lock_gate(&gate);
        match gate.check(&given) {
            Verdict::Right => {
                gate.taken = true;
                Ok(gate.events.clone())
            }
            Verdict::Wrong => Err(RejectReason::Code),
            Verdict::Taken => Err(RejectReason::Full),
            Verdict::Locked => return,
        }
    } else {
        Err(RejectReason::Version)
    };
    match answer {
        Ok(events) => {
            if write_msg(&mut stream, &Msg::Welcome { you: Mark::O })
                .await
                .is_err()
            {
                lock_gate(&gate).taken = false;
                return;
            }
            let (link_tx, mut link_rx) = mpsc::unbounded_channel();
            let peer = spawn_link(stream, link_tx);
            if events.send(HostEvent::Joined(peer)).is_err() {
                return;
            }
            tokio::spawn(async move {
                while let Some(event) = link_rx.recv().await {
                    if events.send(HostEvent::Link(event)).is_err() {
                        break;
                    }
                }
            });
        }
        Err(reason) => {
            let _ = write_msg(&mut stream, &Msg::Reject { reason }).await;
            let _ = stream.shutdown().await;
        }
    }
}

async fn answer_probes(udp: UdpSocket, gate: Arc<Mutex<Gate>>) {
    let reply = serde_json::to_vec(&Probe::Here { v: PROTOCOL }).expect("probe serializes");
    let mut buf = [0u8; 512];
    loop {
        let (len, from) = match udp.recv_from(&mut buf).await {
            Ok(received) => received,
            Err(_) => {
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        let Ok(Probe::Find {
            v: PROTOCOL,
            code: given,
        }) = serde_json::from_slice::<Probe>(&buf[..len])
        else {
            continue;
        };
        let right = lock_gate(&gate).check(&given) == Verdict::Right;
        if right {
            let _ = udp.send_to(&reply, from).await;
        }
    }
}

fn lock_gate(gate: &Mutex<Gate>) -> MutexGuard<'_, Gate> {
    gate.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

async fn write_msg<W: AsyncWrite + Unpin>(writer: &mut W, msg: &Msg) -> io::Result<()> {
    let mut line = serde_json::to_vec(msg)?;
    line.push(b'\n');
    writer.write_all(&line).await
}

async fn read_line(stream: &mut TcpStream) -> io::Result<String> {
    let mut line = Vec::new();
    loop {
        let byte = stream.read_u8().await?;
        if byte == b'\n' {
            break;
        }
        if line.len() >= MAX_LINE {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "line too long"));
        }
        line.push(byte);
    }
    String::from_utf8(line).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
#[path = "net_tests.rs"]
mod tests;
