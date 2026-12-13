use super::*;
use crate::session::Session;

const LOCALHOST: Ipv4Addr = Ipv4Addr::LOCALHOST;
const WAIT: Duration = Duration::from_secs(2);

fn test_code() -> GameCode {
    GameCode::new(LOCALHOST, 1234)
}

async fn host() -> (Server, mpsc::UnboundedReceiver<HostEvent>) {
    let (tx, rx) = mpsc::unbounded_channel();
    let server = start_host(test_code(), 0, 0, tx)
        .await
        .expect("host starts");
    (server, rx)
}

async fn next<T>(rx: &mut mpsc::UnboundedReceiver<T>) -> T {
    timeout(WAIT, rx.recv())
        .await
        .expect("event in time")
        .expect("channel open")
}

#[test]
fn messages_have_the_documented_shape() {
    let cases = [
        (
            Msg::Move { board: 4, cell: 2 },
            serde_json::json!({ "t": "move", "board": 4, "cell": 2 }),
        ),
        (
            Msg::Hello {
                v: 1,
                code: "04N000".into(),
            },
            serde_json::json!({ "t": "hello", "v": 1, "code": "04N000" }),
        ),
        (
            Msg::Welcome { you: Mark::O },
            serde_json::json!({ "t": "welcome", "you": "O" }),
        ),
        (
            Msg::Reject {
                reason: RejectReason::Full,
            },
            serde_json::json!({ "t": "reject", "reason": "full" }),
        ),
        (Msg::Rematch, serde_json::json!({ "t": "rematch" })),
    ];
    for (msg, json) in cases {
        assert_eq!(serde_json::to_value(&msg).unwrap(), json);
    }
}

#[test]
fn view_message_round_trips() {
    let msg = Msg::View(Session::new().snapshot());
    let text = serde_json::to_string(&msg).unwrap();
    assert!(text.starts_with(r#"{"t":"view""#));
    assert_eq!(serde_json::from_str::<Msg>(&text).unwrap(), msg);
}

#[test]
fn broadcast_targets_include_own_subnet() {
    assert_eq!(broadcast_targets(None), vec![Ipv4Addr::BROADCAST]);
    assert_eq!(
        broadcast_targets(Some(Ipv4Addr::new(192, 168, 1, 42))),
        vec![Ipv4Addr::BROADCAST, Ipv4Addr::new(192, 168, 1, 255)]
    );
}

#[tokio::test]
async fn guest_with_right_code_is_welcomed() {
    let (server, mut events) = host().await;
    let (_stream, you) = connect(LOCALHOST, server.tcp_port, test_code())
        .await
        .expect("joins");
    assert_eq!(you, Mark::O);
    assert!(matches!(next(&mut events).await, HostEvent::Joined(_)));
}

#[tokio::test]
async fn guest_with_wrong_code_is_rejected() {
    let (server, _events) = host().await;
    let wrong = GameCode::new(LOCALHOST, 999);
    assert_eq!(
        connect(LOCALHOST, server.tcp_port, wrong)
            .await
            .unwrap_err(),
        JoinError::Rejected(RejectReason::Code)
    );
}

#[tokio::test]
async fn guest_with_other_version_is_rejected() {
    let (server, _events) = host().await;
    let mut stream = TcpStream::connect((LOCALHOST, server.tcp_port))
        .await
        .unwrap();
    let hello = Msg::Hello {
        v: 99,
        code: test_code().compact(),
    };
    write_msg(&mut stream, &hello).await.unwrap();
    let line = read_line(&mut stream).await.unwrap();
    assert_eq!(
        serde_json::from_str::<Msg>(&line).unwrap(),
        Msg::Reject {
            reason: RejectReason::Version
        }
    );
}

#[tokio::test]
async fn second_guest_is_rejected() {
    let (server, _events) = host().await;
    let _first = connect(LOCALHOST, server.tcp_port, test_code())
        .await
        .expect("first joins");
    assert_eq!(
        connect(LOCALHOST, server.tcp_port, test_code())
            .await
            .unwrap_err(),
        JoinError::Rejected(RejectReason::Full)
    );
}

#[tokio::test]
async fn nobody_listening_is_unreachable() {
    let free_port = std::net::TcpListener::bind((LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    assert_eq!(
        connect(LOCALHOST, free_port, test_code())
            .await
            .unwrap_err(),
        JoinError::Unreachable
    );
}

#[tokio::test]
async fn link_carries_messages_both_ways_and_reports_departure() {
    let (server, mut host_events) = host().await;
    let (stream, _) = connect(LOCALHOST, server.tcp_port, test_code())
        .await
        .unwrap();
    let (guest_tx, mut guest_events) = mpsc::unbounded_channel();
    let guest = spawn_link(stream, guest_tx);
    let HostEvent::Joined(host_peer) = next(&mut host_events).await else {
        panic!("expected Joined");
    };

    guest.send(Msg::Move { board: 4, cell: 2 });
    assert!(matches!(
        next(&mut host_events).await,
        HostEvent::Link(LinkEvent::Msg(Msg::Move { board: 4, cell: 2 }))
    ));

    host_peer.send(Msg::Rematch);
    assert!(matches!(
        next(&mut guest_events).await,
        LinkEvent::Msg(Msg::Rematch)
    ));

    guest.send(Msg::Bye);
    assert!(matches!(
        next(&mut host_events).await,
        HostEvent::Link(LinkEvent::Closed)
    ));
}

#[tokio::test]
async fn dropping_the_peer_closes_the_link() {
    let (server, mut host_events) = host().await;
    let (stream, _) = connect(LOCALHOST, server.tcp_port, test_code())
        .await
        .unwrap();
    let (guest_tx, _guest_events) = mpsc::unbounded_channel();
    let guest = spawn_link(stream, guest_tx);
    assert!(matches!(next(&mut host_events).await, HostEvent::Joined(_)));
    drop(guest);
    assert!(matches!(
        next(&mut host_events).await,
        HostEvent::Link(LinkEvent::Closed)
    ));
}

#[tokio::test]
async fn discovery_finds_host_with_matching_code() {
    let (server, _events) = host().await;
    let found = discover(test_code(), server.udp_port, &[LOCALHOST], WAIT).await;
    assert_eq!(found, Some(LOCALHOST));
}

#[tokio::test]
async fn discovery_ignores_other_codes() {
    let (server, _events) = host().await;
    let other = GameCode::new(LOCALHOST, 4321);
    let found = discover(
        other,
        server.udp_port,
        &[LOCALHOST],
        Duration::from_millis(300),
    )
    .await;
    assert_eq!(found, None);
}

fn wrong_code(secret: u16) -> GameCode {
    GameCode::new(LOCALHOST, secret)
}

#[tokio::test]
async fn silent_connection_does_not_hold_up_a_guest() {
    let (server, mut events) = host().await;
    let _silent = TcpStream::connect((LOCALHOST, server.tcp_port))
        .await
        .unwrap();
    let joined = timeout(
        Duration::from_secs(1),
        connect(LOCALHOST, server.tcp_port, test_code()),
    )
    .await;
    assert!(
        matches!(joined, Ok(Ok(_))),
        "guest waited behind a silent connection"
    );
    assert!(matches!(next(&mut events).await, HostEvent::Joined(_)));
}

#[tokio::test]
async fn too_many_wrong_codes_lock_the_game() {
    let (server, mut events) = host().await;
    for secret in 0..MAX_WRONG_CODES as u16 {
        assert_eq!(
            connect(LOCALHOST, server.tcp_port, wrong_code(2000 + secret))
                .await
                .unwrap_err(),
            JoinError::Rejected(RejectReason::Code)
        );
    }
    assert!(matches!(next(&mut events).await, HostEvent::Locked));
    assert!(connect(LOCALHOST, server.tcp_port, test_code())
        .await
        .is_err());
}

#[tokio::test]
async fn repeating_one_wrong_code_does_not_lock() {
    let (server, mut events) = host().await;
    for _ in 0..MAX_WRONG_CODES * 2 {
        assert_eq!(
            connect(LOCALHOST, server.tcp_port, wrong_code(999))
                .await
                .unwrap_err(),
            JoinError::Rejected(RejectReason::Code)
        );
    }
    connect(LOCALHOST, server.tcp_port, test_code())
        .await
        .expect("still joins");
    assert!(matches!(next(&mut events).await, HostEvent::Joined(_)));
}

#[tokio::test]
async fn wrong_codes_in_probes_count_too() {
    let (server, mut events) = host().await;
    for secret in 0..MAX_WRONG_CODES as u16 {
        discover(
            wrong_code(3000 + secret),
            server.udp_port,
            &[LOCALHOST],
            Duration::from_millis(50),
        )
        .await;
    }
    assert!(matches!(next(&mut events).await, HostEvent::Locked));
    let found = discover(
        test_code(),
        server.udp_port,
        &[LOCALHOST],
        Duration::from_millis(300),
    )
    .await;
    assert_eq!(found, None);
}

#[tokio::test]
async fn full_game_answers_full_whatever_the_code() {
    let (server, _events) = host().await;
    let _first = connect(LOCALHOST, server.tcp_port, test_code())
        .await
        .expect("first joins");
    assert_eq!(
        connect(LOCALHOST, server.tcp_port, wrong_code(999))
            .await
            .unwrap_err(),
        JoinError::Rejected(RejectReason::Full)
    );
}
