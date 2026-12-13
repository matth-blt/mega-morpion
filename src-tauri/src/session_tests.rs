use super::*;

const WINNING: Move = Move { board: 2, cell: 2 };

fn about_to_win(session: &mut Session) {
    let mut cells = [[None; 9]; 9];
    cells[2][0] = Some(Mark::X);
    cells[2][1] = Some(Mark::X);
    let mut small = [Small::Open; 9];
    small[0] = Small::X;
    small[1] = Small::X;
    session.game = Game::from_parts(cells, small, Some(2), Mark::X);
}

#[test]
fn new_session_starts_round_one_with_x() {
    let snapshot = Session::new().snapshot();
    assert_eq!(snapshot.round, 1);
    assert_eq!(snapshot.turn, Mark::X);
    assert_eq!(snapshot.score, Score::default());
}

#[test]
fn playing_out_of_turn_is_refused() {
    let mut session = Session::new();
    assert_eq!(
        session.play(Mark::O, Move { board: 4, cell: 4 }),
        Err(PlayError::NotYourTurn)
    );
}

#[test]
fn illegal_move_is_refused() {
    let mut session = Session::new();
    session.play(Mark::X, Move { board: 4, cell: 2 }).unwrap();
    assert_eq!(
        session.play(Mark::O, Move { board: 5, cell: 0 }),
        Err(PlayError::Illegal(MoveError::WrongBoard))
    );
}

#[test]
fn finished_round_is_counted_once() {
    let mut session = Session::new();
    about_to_win(&mut session);
    session.play(Mark::X, WINNING).unwrap();
    assert_eq!(
        session.snapshot().score,
        Score {
            x: 1,
            o: 0,
            draws: 0
        }
    );
    assert_eq!(
        session.play(Mark::O, Move { board: 5, cell: 5 }),
        Err(PlayError::Illegal(MoveError::GameOver))
    );
    assert_eq!(session.snapshot().score.x, 1);
}

#[test]
fn next_round_alternates_starter_and_keeps_score() {
    let mut session = Session::new();
    assert!(!session.next_round());
    about_to_win(&mut session);
    session.play(Mark::X, WINNING).unwrap();
    assert!(session.next_round());
    let snapshot = session.snapshot();
    assert_eq!(
        (snapshot.round, snapshot.turn, snapshot.score.x),
        (2, Mark::O, 1)
    );
    assert_eq!(snapshot.result, Outcome::Ongoing);
    about_to_win(&mut session);
    session.play(Mark::X, WINNING).unwrap();
    assert!(session.next_round());
    assert_eq!(session.snapshot().turn, Mark::X);
}

#[test]
fn rematch_needs_both_votes() {
    let mut session = Session::new();
    assert!(!session.vote_rematch(Mark::X));
    assert_eq!(session.snapshot().votes, Votes::default());
    about_to_win(&mut session);
    session.play(Mark::X, WINNING).unwrap();
    assert!(!session.vote_rematch(Mark::X));
    assert!(!session.vote_rematch(Mark::X));
    assert_eq!(session.snapshot().votes, Votes { x: true, o: false });
    assert!(session.vote_rematch(Mark::O));
    let snapshot = session.snapshot();
    assert_eq!((snapshot.round, snapshot.votes), (2, Votes::default()));
}

#[test]
fn view_reports_votes_from_own_side() {
    let mut snapshot = Session::new().snapshot();
    snapshot.votes = Votes { x: false, o: true };
    let host = View::new(Mode::Host, Some(Mark::X), snapshot.clone());
    assert_eq!(
        host.rematch,
        Rematch {
            me: false,
            peer: true
        }
    );
    let local = View::new(Mode::Local, None, snapshot);
    assert_eq!(
        local.rematch,
        Rematch {
            me: false,
            peer: false
        }
    );
}

#[test]
fn view_serializes_flat_for_the_interface() {
    let view = View::new(Mode::Guest, Some(Mark::O), Session::new().snapshot());
    let json = serde_json::to_value(&view).unwrap();
    assert_eq!(json["mode"], "guest");
    assert_eq!(json["me"], "O");
    assert_eq!(json["turn"], "X");
    assert_eq!(json["round"], 1);
    assert_eq!(json["result"], serde_json::json!({ "kind": "ongoing" }));
    assert_eq!(
        json["score"],
        serde_json::json!({ "X": 0, "O": 0, "draws": 0 })
    );
    assert_eq!(
        json["rematch"],
        serde_json::json!({ "me": false, "peer": false })
    );
    assert_eq!(json["cells"][4][4], serde_json::Value::Null);
    assert_eq!(json["playable"][0], true);
    assert_eq!(json["last"], serde_json::Value::Null);
}
