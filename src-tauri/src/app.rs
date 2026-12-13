//! What the interface drives: local play, hosting and joining, independent of Tauri.

use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;
use tokio::sync::mpsc;

use crate::code::GameCode;
use crate::game::{Mark, Move};
use crate::net::{self, HostEvent, JoinError, LinkEvent, Msg, Peer, RejectReason, Server};
use crate::session::{Mode, PlayError, Session, Snapshot, View};

/// Something the user should know about, sent to the interface as a snake_case key
/// that it translates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    NoNetwork,
    BadCode,
    BadIp,
    NoGame,
    WaitingForPeer,
    AlreadyHosting,
    HostFailed,
    Unreachable,
    WrongCode,
    VersionMismatch,
    GameFull,
    BadReply,
    NotYourTurn,
    IllegalMove,
    PeerLeft,
    TooManyAttempts,
}

/// Where the app pushes updates for the interface.
pub trait Ui: Send + Sync + 'static {
    /// A new state to render.
    fn view(&self, view: &View);
    /// The guest joined the hosted game.
    fn peer_joined(&self);
    /// The other player is gone; `reason` is shown to the user.
    fn peer_left(&self, reason: Problem);
    /// The hosted game closed before anyone joined; `reason` is shown to the user.
    fn host_stopped(&self, reason: Problem);
}

/// Network settings; the defaults are the real ports and the detected local address.
#[derive(Clone, Debug)]
pub struct Config {
    pub tcp_port: u16,
    pub udp_port: u16,
    pub local_ip: Option<Ipv4Addr>,
    pub discovery_wait: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            tcp_port: net::TCP_PORT,
            udp_port: net::UDP_PORT,
            local_ip: None,
            discovery_wait: Duration::from_millis(1500),
        }
    }
}

/// Answer of [`App::host_game`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HostInfo {
    pub code: String,
    pub ip: String,
}

/// Answer of [`App::find_host`]; `source` is `"network"` or `"code"`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Found {
    pub ip: String,
    pub source: &'static str,
}

enum State {
    Idle,
    Local(Session),
    Host {
        session: Session,
        peer: Option<Peer>,
        _server: Server,
    },
    Guest {
        peer: Peer,
        me: Mark,
        last: Option<Snapshot>,
    },
}

struct Inner {
    epoch: u64,
    state: State,
}

/// The game controller shared by every Tauri command.
pub struct App<U: Ui> {
    ui: Arc<U>,
    config: Config,
    inner: Arc<Mutex<Inner>>,
}

impl<U: Ui> Clone for App<U> {
    fn clone(&self) -> Self {
        App {
            ui: Arc::clone(&self.ui),
            config: self.config.clone(),
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<U: Ui> App<U> {
    /// Creates an idle app with the real network settings.
    pub fn new(ui: U) -> Self {
        App::with_config(ui, Config::default())
    }

    /// Creates an idle app with custom network settings.
    pub fn with_config(ui: U, config: Config) -> Self {
        App {
            ui: Arc::new(ui),
            config,
            inner: Arc::new(Mutex::new(Inner {
                epoch: 0,
                state: State::Idle,
            })),
        }
    }

    /// Starts a game on this screen, both players taking turns.
    pub fn start_local(&self) -> View {
        let session = Session::new();
        let view = View::new(Mode::Local, None, session.snapshot());
        self.replace(State::Local(session));
        view
    }

    /// Opens a hosted game and waits for a guest in the background.
    ///
    /// # Errors
    /// The problem when there is no network or the ports are taken.
    pub async fn host_game(&self) -> Result<HostInfo, Problem> {
        self.leave();
        let ip = self.local_ip().ok_or(Problem::NoNetwork)?;
        let code = GameCode::random(ip);
        let (tx, rx) = mpsc::unbounded_channel();
        let server = net::start_host(code, self.config.tcp_port, self.config.udp_port, tx)
            .await
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::AddrInUse => Problem::AlreadyHosting,
                _ => Problem::HostFailed,
            })?;
        let epoch = self.replace(State::Host {
            session: Session::new(),
            peer: None,
            _server: server,
        });
        tokio::spawn(self.clone().host_loop(epoch, rx));
        Ok(HostInfo {
            code: code.to_string(),
            ip: ip.to_string(),
        })
    }

    /// Looks for the host of `code` on the network, then falls back to the address in the code.
    ///
    /// # Errors
    /// The problem when the code is malformed or there is no network.
    pub async fn find_host(&self, code: &str) -> Result<Found, Problem> {
        let code = GameCode::parse(code).ok_or(Problem::BadCode)?;
        let own = self.local_ip();
        let targets = net::broadcast_targets(own);
        let wait = self.config.discovery_wait;
        if let Some(ip) = net::discover(code, self.config.udp_port, &targets, wait).await {
            return Ok(Found {
                ip: ip.to_string(),
                source: "network",
            });
        }
        let own = own.ok_or(Problem::NoNetwork)?;
        Ok(Found {
            ip: code.guess_ip(own).to_string(),
            source: "code",
        })
    }

    /// Joins the host at `ip` with `code`; the first view then arrives through [`Ui::view`].
    ///
    /// # Errors
    /// The problem when the input is malformed or the host is unreachable or refuses.
    pub async fn join_game(&self, code: &str, ip: &str) -> Result<(), Problem> {
        let code = GameCode::parse(code).ok_or(Problem::BadCode)?;
        let ip: Ipv4Addr = ip.trim().parse().map_err(|_| Problem::BadIp)?;
        self.leave();
        let (stream, me) = net::connect(ip, self.config.tcp_port, code)
            .await
            .map_err(join_problem)?;
        let (tx, rx) = mpsc::unbounded_channel();
        let peer = net::spawn_link(stream, tx);
        let epoch = self.replace(State::Guest {
            peer,
            me,
            last: None,
        });
        tokio::spawn(self.clone().guest_loop(epoch, rx));
        Ok(())
    }

    /// Plays a move for whoever may play from this app.
    ///
    /// # Errors
    /// The problem when no game is running or the move is refused.
    pub fn play(&self, board: usize, cell: usize) -> Result<(), Problem> {
        let mv = Move { board, cell };
        let mut inner = self.lock();
        match &mut inner.state {
            State::Idle => Err(Problem::NoGame),
            State::Local(session) => {
                session.play(session.turn(), mv).map_err(play_problem)?;
                self.ui
                    .view(&View::new(Mode::Local, None, session.snapshot()));
                Ok(())
            }
            State::Host {
                session,
                peer: Some(peer),
                ..
            } => {
                session.play(Mark::X, mv).map_err(play_problem)?;
                self.publish(session, peer);
                Ok(())
            }
            State::Host { peer: None, .. } => Err(Problem::WaitingForPeer),
            State::Guest { peer, .. } => {
                peer.send(Msg::Move { board, cell });
                Ok(())
            }
        }
    }

    /// Asks for another round: immediate in local play, a vote online.
    ///
    /// # Errors
    /// [`Problem::NoGame`] when no game is running.
    pub fn rematch(&self) -> Result<(), Problem> {
        let mut inner = self.lock();
        match &mut inner.state {
            State::Idle | State::Host { peer: None, .. } => Err(Problem::NoGame),
            State::Local(session) => {
                if session.next_round() {
                    self.ui
                        .view(&View::new(Mode::Local, None, session.snapshot()));
                }
                Ok(())
            }
            State::Host {
                session,
                peer: Some(peer),
                ..
            } => {
                session.vote_rematch(Mark::X);
                self.publish(session, peer);
                Ok(())
            }
            State::Guest { peer, .. } => {
                peer.send(Msg::Rematch);
                Ok(())
            }
        }
    }

    /// Ends the current game and tells the other player.
    pub fn leave(&self) {
        self.replace(State::Idle);
    }

    /// Returns the current view, if a game is shown.
    pub fn view(&self) -> Option<View> {
        let inner = self.lock();
        match &inner.state {
            State::Idle => None,
            State::Local(session) => Some(View::new(Mode::Local, None, session.snapshot())),
            State::Host { session, .. } => {
                Some(View::new(Mode::Host, Some(Mark::X), session.snapshot()))
            }
            State::Guest { me, last, .. } => last
                .clone()
                .map(|snapshot| View::new(Mode::Guest, Some(*me), snapshot)),
        }
    }

    async fn host_loop(self, epoch: u64, mut events: mpsc::UnboundedReceiver<HostEvent>) {
        while let Some(event) = events.recv().await {
            let mut inner = self.lock();
            if inner.epoch != epoch {
                return;
            }
            if let HostEvent::Locked = event {
                inner.state = State::Idle;
                self.ui.host_stopped(Problem::TooManyAttempts);
                return;
            }
            let State::Host { session, peer, .. } = &mut inner.state else {
                return;
            };
            match event {
                HostEvent::Joined(joined) => {
                    self.ui.peer_joined();
                    self.publish(session, &joined);
                    *peer = Some(joined);
                }
                HostEvent::Link(LinkEvent::Msg(Msg::Move { board, cell })) => {
                    let _ = session.play(Mark::O, Move { board, cell });
                    if let Some(peer) = peer {
                        self.publish(session, peer);
                    }
                }
                HostEvent::Link(LinkEvent::Msg(Msg::Rematch)) => {
                    session.vote_rematch(Mark::O);
                    if let Some(peer) = peer {
                        self.publish(session, peer);
                    }
                }
                HostEvent::Link(LinkEvent::Msg(_)) | HostEvent::Locked => {}
                HostEvent::Link(LinkEvent::Closed) => {
                    *peer = None;
                    self.ui.peer_left(Problem::PeerLeft);
                    return;
                }
            }
        }
    }

    async fn guest_loop(self, epoch: u64, mut events: mpsc::UnboundedReceiver<LinkEvent>) {
        while let Some(event) = events.recv().await {
            let mut inner = self.lock();
            if inner.epoch != epoch {
                return;
            }
            match event {
                LinkEvent::Msg(Msg::View(snapshot)) => {
                    let State::Guest { me, last, .. } = &mut inner.state else {
                        return;
                    };
                    self.ui
                        .view(&View::new(Mode::Guest, Some(*me), snapshot.clone()));
                    *last = Some(snapshot);
                }
                LinkEvent::Msg(_) => {}
                LinkEvent::Closed => {
                    inner.state = State::Idle;
                    self.ui.peer_left(Problem::PeerLeft);
                    return;
                }
            }
        }
    }

    fn publish(&self, session: &Session, peer: &Peer) {
        let snapshot = session.snapshot();
        peer.send(Msg::View(snapshot.clone()));
        self.ui
            .view(&View::new(Mode::Host, Some(Mark::X), snapshot));
    }

    fn replace(&self, state: State) -> u64 {
        let mut inner = self.lock();
        match &inner.state {
            State::Host {
                peer: Some(peer), ..
            }
            | State::Guest { peer, .. } => peer.send(Msg::Bye),
            _ => {}
        }
        inner.epoch += 1;
        inner.state = state;
        inner.epoch
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn local_ip(&self) -> Option<Ipv4Addr> {
        self.config.local_ip.or_else(net::local_ipv4)
    }
}

fn join_problem(error: JoinError) -> Problem {
    match error {
        JoinError::Unreachable => Problem::Unreachable,
        JoinError::Rejected(RejectReason::Code) => Problem::WrongCode,
        JoinError::Rejected(RejectReason::Version) => Problem::VersionMismatch,
        JoinError::Rejected(RejectReason::Full) => Problem::GameFull,
        JoinError::Protocol => Problem::BadReply,
    }
}

fn play_problem(error: PlayError) -> Problem {
    match error {
        PlayError::NotYourTurn => Problem::NotYourTurn,
        PlayError::Illegal(_) => Problem::IllegalMove,
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
