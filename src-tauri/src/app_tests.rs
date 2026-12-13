use super::*;
use serde_json::Value;
use tokio::time::timeout;

#[derive(Debug)]
enum UiEvent {
    View(Value),
    Joined,
    Left(Problem),
    Stopped(Problem),
}

struct FakeUi(mpsc::UnboundedSender<UiEvent>);

impl Ui for FakeUi {
    fn view(&self, view: &View) {
        let _ = self
            .0
            .send(UiEvent::View(serde_json::to_value(view).unwrap()));
    }

    fn peer_joined(&self) {
        let _ = self.0.send(UiEvent::Joined);
    }

    fn peer_left(&self, reason: Problem) {
        let _ = self.0.send(UiEvent::Left(reason));
    }

    fn host_stopped(&self, reason: Problem) {
        let _ = self.0.send(UiEvent::Stopped(reason));
    }
}

fn app(tcp_port: u16, udp_port: u16) -> (App<FakeUi>, mpsc::UnboundedReceiver<UiEvent>) {
    let (tx, rx) = mpsc::unbounded_channel();
    let config = Config {
        tcp_port,
        udp_port,
        local_ip: Some(Ipv4Addr::LOCALHOST),
        discovery_wait: Duration::from_millis(300),
    };
    (App::with_config(FakeUi(tx), config), rx)
}

async fn next(rx: &mut mpsc::UnboundedReceiver<UiEvent>) -> UiEvent {
    timeout(Duration::from_secs(2), rx.recv())
        .await
        .expect("ui event in time")
        .expect("ui channel open")
}

async fn next_view(rx: &mut mpsc::UnboundedReceiver<UiEvent>) -> Value {
    loop {
        if let UiEvent::View(view) = next(rx).await {
            return view;
        }
    }
}

#[test]
fn local_game_plays_both_sides() {
    let (app, mut ui) = app(0, 0);
    assert_eq!(app.start_local().mode, Mode::Local);
    app.play(4, 2).unwrap();
    app.play(2, 4).unwrap();
    assert!(app.play(7, 7).is_err());
    let current = serde_json::to_value(app.view().unwrap()).unwrap();
    assert_eq!(current["cells"][4][2], "X");
    assert_eq!(current["cells"][2][4], "O");
    assert_eq!(current["turn"], "X");
    assert!(matches!(ui.try_recv(), Ok(UiEvent::View(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn host_and_guest_play_over_the_network() {
    let (host, mut host_ui) = app(48211, 48212);
    let (guest, mut guest_ui) = app(48211, 48212);

    let info = host.host_game().await.expect("host opens");
    let found = guest.find_host(&info.code).await.expect("host found");
    assert!(found.ip == "127.0.0.1" || found.source == "network");
    guest
        .join_game(&info.code, &found.ip)
        .await
        .expect("guest joins");

    assert!(matches!(next(&mut host_ui).await, UiEvent::Joined));
    assert_eq!(next_view(&mut host_ui).await["me"], "X");
    let first = next_view(&mut guest_ui).await;
    assert_eq!(first["mode"], "guest");
    assert_eq!(first["me"], "O");

    host.play(4, 2).unwrap();
    let seen = next_view(&mut guest_ui).await;
    assert_eq!(seen["cells"][4][2], "X");
    assert_eq!(seen["turn"], "O");
    next_view(&mut host_ui).await;

    guest.play(0, 0).unwrap();
    assert_eq!(next_view(&mut guest_ui).await["turn"], "O");
    next_view(&mut host_ui).await;

    guest.play(2, 4).unwrap();
    assert_eq!(next_view(&mut host_ui).await["cells"][2][4], "O");
    next_view(&mut guest_ui).await;

    guest.leave();
    loop {
        if let UiEvent::Left(reason) = next(&mut host_ui).await {
            assert_eq!(reason, Problem::PeerLeft);
            break;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn joining_with_wrong_code_explains_why() {
    let (host, _host_ui) = app(48221, 48222);
    let (guest, _guest_ui) = app(48221, 48222);
    let info = host.host_game().await.unwrap();
    let wrong = (0..2u16)
        .map(|secret| GameCode::new(Ipv4Addr::LOCALHOST, secret))
        .find(|code| code.to_string() != info.code)
        .unwrap();
    let error = guest
        .join_game(&wrong.to_string(), "127.0.0.1")
        .await
        .unwrap_err();
    assert_eq!(error, Problem::WrongCode);
}

#[tokio::test]
async fn malformed_input_is_refused_before_connecting() {
    let (guest, _ui) = app(48231, 48232);
    assert_eq!(
        guest.join_game("ABC", "127.0.0.1").await.unwrap_err(),
        Problem::BadCode
    );
    assert_eq!(
        guest.join_game("04N000", "not an ip").await.unwrap_err(),
        Problem::BadIp
    );
    assert_eq!(
        guest.find_host("??????").await.unwrap_err(),
        Problem::BadCode
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn hosting_twice_on_the_same_ports_fails_clearly() {
    let (first, _a) = app(48241, 48242);
    let (second, _b) = app(48241, 48242);
    first.host_game().await.unwrap();
    assert_eq!(
        second.host_game().await.unwrap_err(),
        Problem::AlreadyHosting
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_codes_close_the_hosted_game() {
    let (host, mut host_ui) = app(48251, 48252);
    let (guest, _guest_ui) = app(48251, 48252);
    let info = host.host_game().await.unwrap();
    let wrong_codes = (0..)
        .map(|secret| GameCode::new(Ipv4Addr::LOCALHOST, secret).to_string())
        .filter(|code| *code != info.code)
        .take(net::MAX_WRONG_CODES);
    for wrong in wrong_codes {
        assert!(guest.join_game(&wrong, "127.0.0.1").await.is_err());
    }
    match next(&mut host_ui).await {
        UiEvent::Stopped(reason) => assert_eq!(reason, Problem::TooManyAttempts),
        other => panic!("expected Stopped, got {other:?}"),
    }
    assert!(host.view().is_none());
}

#[test]
fn problems_reach_the_interface_as_snake_case_keys() {
    let keys = [
        (Problem::TooManyAttempts, "too_many_attempts"),
        (Problem::BadIp, "bad_ip"),
        (Problem::WaitingForPeer, "waiting_for_peer"),
    ];
    for (problem, key) in keys {
        assert_eq!(serde_json::to_value(problem).unwrap(), key);
    }
}

#[tokio::test]
async fn playing_without_a_game_is_refused() {
    let (app, _ui) = app(48261, 48262);
    assert_eq!(app.play(0, 0).unwrap_err(), Problem::NoGame);
    assert_eq!(app.rematch().unwrap_err(), Problem::NoGame);
}
